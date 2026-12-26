//! Render-layer isolation for per-view presentation projections.
//!
//! [`PresentedForView`](ambition_sim_view::PresentedForView) records projection
//! ownership and [`PresentsView`](ambition_sim_view::PresentsView) records camera
//! ownership. With multiple views this module maps their stable sorted order onto a
//! private render-layer band. Single-view compositions are left unchanged. When views
//! collapse back to one, projections return to their declared resting layers.

use bevy::camera::visibility::RenderLayers;
use bevy::prelude::*;

use ambition_platformer2d_shared_tangle::camera_layers::{
    captured_projection_layer, live_room_band, live_room_window_layer, MainCamera, PrivateCameraLayer, LIVE_ROOM_RENDER_LAYER_BASE,
    LIVE_ROOM_RENDER_LAYER_LAST, LIVE_ROOM_WINDOW_LAYER_BASE, LIVE_ROOM_WINDOW_LAYER_LAST,
    PARALLAX_BACKGROUND_LAYER,
    PORTAL_WINDOW_RENDER_LAYER, RETIRED_ROOM_RENDER_LAYER,
    RETIRED_ROOM_WINDOW_LAYER,
};

/// Render layers to restore when a per-view projection is no longer isolated.
///
/// Most projections need no component and return to the default world layer. Families
/// with a non-default base layer must record it here because isolation temporarily
/// replaces the projection's full mask.
#[derive(Component, Clone, Debug)]
pub struct ProjectionRestingLayers(pub RenderLayers);

/// A per-view drawing that portal captures also draw while the views are
/// isolated: scenery of the room, and not something of one player's view. On
/// the source only, so a capture draws one copy.
#[derive(Component, Clone, Copy, Debug)]
pub struct SeenByCaptures;

/// A lighting veil draws in gameplay outputs above portal captures.
pub(super) fn lighting_layers() -> (RenderLayers, ProjectionRestingLayers) {
    let layers = RenderLayers::layer(PARALLAX_BACKGROUND_LAYER);
    (layers.clone(), ProjectionRestingLayers(layers))
}

/// Give each camera only its own view's projections.
///
/// `With<MainCamera>`, not `With<Camera2d>`, as in the camera stage: the portal
/// view-cone renderer spawns offscreen capture `Camera2d`s and the cube menu
/// spawns a `Camera3d`. A capture rig is a lens inside the simulation, not an
/// observer, so it presents no view.
///
/// This system is the only writer of `RenderLayers` on anything keyed by
/// `PresentedForView` and on its descendants. `RenderLayers` does not inherit
/// down a hierarchy in Bevy, so an unvisited child (for example a nameplate's
/// outline copy) would keep drawing into both cameras.
///
/// So a projection does not set its own layer; it declares the layer it rests
/// on ([`ProjectionRestingLayers`]), and this pass restores that. The room's
/// parallax panels need this.
pub fn isolate_per_view_projections(
    mut commands: Commands,
    views: Query<(Entity, &ambition_sim_view::LocalViewId), With<ambition_sim_view::LocalView>>,
    cameras: Query<(Entity, Option<&ambition_sim_view::PresentsView>), With<MainCamera>>,
    projections: Query<(
        Entity,
        &ambition_sim_view::PresentedForView,
        Has<SeenByCaptures>,
        Option<&ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>,
    )>,
    rooms: Query<
        &ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance,
        With<ambition_platformer2d_shared_tangle::lifecycle::RoomInstanceRoot>,
    >,
    children: Query<&Children>,
    // Read on every entity of a projection's subtree: a root can rest on a
    // private layer while its children rest on the world layer.
    resting: Query<&ProjectionRestingLayers>,
    // One mutable query on `RenderLayers` for cameras, projections, and
    // children. Two queries split by `With`/`Without` would need to stay
    // disjoint as the population grows.
    mut layers: Query<&mut RenderLayers>,
) {
    // Sorted by the view's stable ordinal, so a view's layer is the same on
    // every frame and run. Archetype order is not, and the sort is cheap.
    let mut ordered: Vec<(ambition_sim_view::LocalViewId, Entity)> =
        views.iter().map(|(view, id)| (*id, view)).collect();
    ordered.sort();

    // With one observer there is nothing to isolate.
    let isolating = ordered.len() > 1;

    let on_hand = ambition_sim_view::ViewsOnHand::survey(ordered.iter().map(|(_, view)| *view));

    for (camera, link) in &cameras {
        // The camera's own link, through the shared binding rule. A camera that
        // names none of several views is refused there and arrives as `None`: it
        // keeps the world and gets no view's text.
        let wanted = on_hand
            .presented_by(link.copied())
            .and_then(|view| view_layer(&ordered, view, isolating));
        match layers.get_mut(camera) {
            Ok(mut current) => {
                // Keep the authored layers and rewrite only the view band. A host
                // composes its camera's layers (world, parallax, and the portal
                // window layer when enabled); this pass owns only one band.
                let base = without_view_layers(&current);
                let desired = match wanted {
                    Some(layer) => base.with(layer),
                    None => base,
                };
                if *current != desired {
                    *current = desired;
                }
            }
            Err(_) => {
                // A camera with no authored layers renders layer 0, so the
                // default is its base. Nothing is inserted while single-view.
                if let Some(layer) = wanted {
                    commands
                        .entity(camera)
                        .insert(RenderLayers::default().with(layer));
                }
            }
        }
    }

    for (root, key, seen_by_captures, stamp) in &projections {
        let band = view_layer(&ordered, key.0, isolating);
        let captured = seen_by_captures.then(|| {
            captured_projection_layer(stamp.and_then(|stamp| live_room_band(rooms.iter().copied(), stamp.0)))
        });

        // The projection and its descendants; see the system doc.
        let mut pending: Vec<Entity> = vec![root];
        while let Some(entity) = pending.pop() {
            let desired = match band {
                Some(layer) => match captured {
                    Some(captured) => RenderLayers::from_layers(&[layer, captured]),
                    None => RenderLayers::none().with(layer),
                },
                // Isolating, but the named view is gone. No camera may draw
                // it, so the mask is empty.
                None if isolating => RenderLayers::none(),
                // Not isolating: back to this entity's resting layers. Usually
                // the world layer; a family that rests elsewhere declares it
                // with `ProjectionRestingLayers`.
                None => resting
                    .get(entity)
                    .map(|resting| resting.0.clone())
                    .unwrap_or_default(),
            };
            match layers.get_mut(entity) {
                Ok(mut current) => {
                    if *current != desired {
                        *current = desired.clone();
                    }
                }
                Err(_) => {
                    if isolating {
                        commands.entity(entity).insert(desired.clone());
                    }
                }
            }
            if let Ok(kids) = children.get(entity) {
                pending.extend(kids.iter());
            }
        }
    }
}

/// A portal window kept to one observer's camera
/// ([`PortalWindowFor`](ambition_portal2d_presentation::PortalWindowFor), V1)
/// is that view's projection, so [`isolate_per_view_projections`] draws it in
/// that camera alone. Its layers at that moment are what it rests on. When the
/// window is no longer kept to one view, it returns to them, and
/// [`isolate_live_rooms`] bands it again.
#[cfg(feature = "portal_render")]
#[allow(clippy::type_complexity)]
pub fn present_portal_windows_for_their_views(
    mut commands: Commands,
    windows: Query<
        (
            Entity,
            Option<&ambition_portal2d_presentation::PortalWindowFor>,
            Option<&ambition_sim_view::PresentedForView>,
            Option<&RenderLayers>,
            Option<&ProjectionRestingLayers>,
        ),
        With<ambition_portal2d_presentation::PortalConeMesh>,
    >,
) {
    for (entity, kept, presented, layers, resting) in &windows {
        match (kept, presented) {
            (Some(kept), Some(presented)) if presented.0 == kept.0 => {}
            (Some(kept), _) => {
                let mut window = commands.entity(entity);
                window.insert(ambition_sim_view::PresentedForView(kept.0));
                if resting.is_none() {
                    window.insert(ProjectionRestingLayers(layers.cloned().unwrap_or_default()));
                }
            }
            (None, Some(_)) => {
                let mut window = commands.entity(entity);
                window.remove::<(ambition_sim_view::PresentedForView, ProjectionRestingLayers)>();
                if let Some(resting) = resting {
                    window.insert(resting.0.clone());
                }
            }
            (None, None) => {}
        }
    }
}

/// Keep each drawable that presents a body (`PresentationOf`) in its body's
/// live room (view half, cut V2g).
///
/// A shield bubble, a clock bar, a rope or a trapdoor is drawn where its body
/// is. So it takes the body's `InRoomInstance`, and [`isolate_live_rooms`]
/// draws it only in the views that frame the body's room. The body is the
/// authority: when the body goes into another live room, the drawable goes
/// with it on the same frame. A body with no stamp is in the sole live room,
/// so its drawable carries no stamp either and every camera draws it.
///
/// A view's own projections (`PresentedForView`) are not changed here; they
/// belong to the per-view pass.
#[allow(clippy::type_complexity)]
pub fn stamp_presentations_with_their_subject_s_room(
    mut commands: Commands,
    live: ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
    drawables: Query<
        (
            Entity,
            &ambition_platformer2d_shared_tangle::lifecycle::PresentationOf,
            Option<&ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>,
        ),
        Without<ambition_sim_view::PresentedForView>,
    >,
) {
    for (drawable, subject, stamp) in &drawables {
        let wanted = live.stamped(subject.0);
        if stamp.map(|stamp| stamp.0) == wanted {
            continue;
        }
        // A teardown can despawn the drawable in this frame; then there is
        // nothing to keep in a room.
        match wanted {
            Some(room) => {
                commands
                    .entity(drawable)
                    .try_insert(ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance(room));
            }
            None => {
                commands
                    .entity(drawable)
                    .try_remove::<ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>();
            }
        }
    }
}

/// Give each camera only the live room its view frames (view half, cut V3).
///
/// Live rooms use one coordinate space, so a camera that draws the world layer
/// draws two live rooms on top of each other. While two or more rooms are
/// live, an entity stamped into a live room (`InRoomInstance`), and its
/// descendants, draw on that room's band in place of the world layer, and each
/// main camera adds the band of the room its view frames
/// (`ResolvedCameraFrame::room`). With one live room nothing is banded, and a
/// banded entity returns to the world layer.
///
/// While rooms are banded, an entity stamped into a room that is not live
/// draws on [`RETIRED_ROOM_RENDER_LAYER`], which no camera draws. A replay
/// writes its trail for the room it replaces, and that room retires a tick
/// later while the trail's particles live on. On the world layer every
/// camera drew them, so Bob saw Alice's trail in his own room.
///
/// The through-portal window layer moves the same way, to a band of its own:
/// a window stamped into a live room draws on that room's window layer, and
/// a main camera that draws the window layer adds the window layer of the
/// room its view frames. Each camera drew the window layer before, so the
/// window of one room was drawn in the view of the other. It is not the room
/// band, because the capture of a window adds that band to see the room, and
/// would then capture its own window.
///
/// Only the world layer and the window layer move. An unstamped entity stays
/// on them, and every camera draws it. An entity that draws on neither (a
/// parallax panel) keeps its layers. A view's own projections belong to
/// [`isolate_per_view_projections`], so this pass does not enter a
/// `PresentedForView` subtree, and the two passes write different bands of a
/// camera's mask.
#[allow(clippy::type_complexity)]
pub fn isolate_live_rooms(
    mut commands: Commands,
    rooms: Query<
        &ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance,
        With<ambition_platformer2d_shared_tangle::lifecycle::RoomInstanceRoot>,
    >,
    views: Query<(Entity, &ambition_sim_view::camera_snapshot::ResolvedCameraSnapshot), With<ambition_sim_view::LocalView>>,
    cameras: Query<(Entity, Option<&ambition_sim_view::PresentsView>), With<MainCamera>>,
    stamped: Query<
        (Entity, &ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance),
        Without<ambition_sim_view::PresentedForView>,
    >,
    per_view: Query<(), With<ambition_sim_view::PresentedForView>>,
    children: Query<&Children>,
    mut layers: Query<&mut RenderLayers>,
    // What can make a room mask stale; see the gate before the walk.
    restamped: Query<
        (),
        Or<(
            Changed<ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>,
            Changed<Children>,
            Added<ambition_sim_view::PresentedForView>,
        )>,
    >,
    mut unlayered: RemovedComponents<RenderLayers>,
    mut walked_for: Local<Option<Vec<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>>>,
) {
    // In instance order, so a room keeps its band while the rooms around it
    // stay live.
    let bands: Vec<_> = rooms
        .iter()
        .map(|room| (*room, ambition_platformer2d_shared_tangle::camera_layers::live_room_band(rooms.iter().copied(), *room)))
        .collect();
    let band = |room| bands.iter().find(|(live, _)| *live == room).and_then(|(_, band)| *band);

    let banding = rooms.iter().nth(1).is_some();
    // Before this run writes any mask: a write of this run would read as changed.
    // `iter_mut` hands out `Mut` and marks nothing until a write.
    let relayered = banding && layers.iter_mut().any(|layer| layer.is_changed());
    let on_hand = ambition_sim_view::ViewsOnHand::survey(views.iter().map(|(view, _)| view));
    for (camera, link) in &cameras {
        let wanted = on_hand
            .presented_by(link.copied())
            .and_then(|view| views.get(view).ok())
            .and_then(|(_, resolved)| resolved.frame())
            .and_then(|frame| band(frame.room));
        match layers.get_mut(camera) {
            Ok(mut current) => {
                let base = without_room_layers(&current);
                let desired = match wanted {
                    // A camera that draws windows draws those of its room.
                    Some(layer) if base.intersects(&RenderLayers::layer(PORTAL_WINDOW_RENDER_LAYER)) => {
                        base.with(layer).with(live_room_window_layer(layer))
                    }
                    Some(layer) => base.with(layer),
                    None => base,
                };
                if *current != desired {
                    *current = desired;
                }
            }
            Err(_) => {
                if let Some(layer) = wanted {
                    commands.entity(camera).insert(RenderLayers::default().with(layer));
                }
            }
        }
    }

    // ⭐ WALK ONLY WHEN A MASK CAN BE STALE. The walk visits every entity of
    // every room, and its masks change only when: the live-room set or its
    // order changes; an entity gets a stamp, a child, or a `PresentedForView`;
    // a mask is removed; or, while rooms are banded, another system writes a
    // mask (with one live room no other system writes a room band). This
    // system's own writes are not changes on its next run. Walking every
    // frame gave the same masks (perf_probe: 444-2,773 allocations a frame).
    let live: Vec<_> = rooms.iter().copied().collect();
    let removed = unlayered.read().count() > 0;
    if walked_for.as_ref() == Some(&live)
        && !removed
        && restamped.is_empty()
        && !relayered
    {
        return;
    }
    *walked_for = Some(live);
    for (root, stamp) in &stamped {
        let wanted = band(stamp.0).or(banding.then_some(RETIRED_ROOM_RENDER_LAYER));
        let mut pending: Vec<Entity> = vec![root];
        while let Some(entity) = pending.pop() {
            if entity != root && per_view.contains(entity) {
                continue;
            }
            match layers.get_mut(entity) {
                Ok(mut current) => {
                    let desired = in_room_band(&current, wanted);
                    if *current != desired {
                        *current = desired;
                    }
                }
                Err(_) => {
                    // No mask is the world layer.
                    if let Some(layer) = wanted {
                        commands.entity(entity).try_insert(RenderLayers::none().with(layer));
                    }
                }
            }
            if let Ok(kids) = children.get(entity) {
                pending.extend(kids.iter());
            }
        }
    }
}

/// A layer that this pass puts in place of the world layer: a live room's
/// band, or the layer of a room that is not live.
fn is_room_layer(layer: usize) -> bool {
    layer == RETIRED_ROOM_RENDER_LAYER
        || (LIVE_ROOM_RENDER_LAYER_BASE..=LIVE_ROOM_RENDER_LAYER_LAST).contains(&layer)
}

/// A layer that this pass puts in place of the window layer: a live room's
/// window layer, or the window layer of a room that is not live.
fn is_room_window_layer(layer: usize) -> bool {
    layer == RETIRED_ROOM_WINDOW_LAYER
        || (LIVE_ROOM_WINDOW_LAYER_BASE..=LIVE_ROOM_WINDOW_LAYER_LAST).contains(&layer)
}

/// The window layer that goes with room layer `room_layer`.
fn room_window_layer(room_layer: usize) -> usize {
    if room_layer == RETIRED_ROOM_RENDER_LAYER {
        RETIRED_ROOM_WINDOW_LAYER
    } else {
        live_room_window_layer(room_layer)
    }
}

/// A mask with the live-room bands cleared: what a camera draws when its view
/// frames no banded room.
fn without_room_layers(layers: &RenderLayers) -> RenderLayers {
    let mut base = layers.clone();
    for layer in layers.iter() {
        if is_room_layer(layer) || is_room_window_layer(layer) {
            base = base.without(layer);
        }
    }
    base
}

/// An entity's mask with its world layer on room band `wanted` and its window
/// layer on the window layer of that band, or back on the world layer and the
/// window layer when `wanted` is `None`.
fn in_room_band(layers: &RenderLayers, wanted: Option<usize>) -> RenderLayers {
    // The mask the entity rests on, with one live room.
    let mut resting = without_room_layers(layers);
    if layers.iter().any(is_room_layer) {
        resting = resting.with(0);
    }
    if layers.iter().any(is_room_window_layer) {
        resting = resting.with(PORTAL_WINDOW_RENDER_LAYER);
    }
    let Some(layer) = wanted else {
        return resting;
    };
    let mut banded = resting.clone();
    if resting.intersects(&RenderLayers::layer(0)) {
        banded = banded.without(0).with(layer);
    }
    if resting.intersects(&RenderLayers::layer(PORTAL_WINDOW_RENDER_LAYER)) {
        banded = banded.without(PORTAL_WINDOW_RENDER_LAYER).with(room_window_layer(layer));
    }
    banded
}

/// The layer a view's projections draw on, or `None` when nothing is being
/// isolated or the named view is not live.
fn view_layer(
    ordered: &[(ambition_sim_view::LocalViewId, Entity)],
    view: Entity,
    isolating: bool,
) -> Option<usize> {
    if !isolating {
        return None;
    }
    ordered
        .iter()
        .position(|(_, candidate)| *candidate == view)
        .map(|ordinal| PrivateCameraLayer::LocalView.at(ordinal))
}

/// A camera's authored layers with the per-view band cleared: what it renders
/// if no view claims it.
///
/// Derived, not stored. A base saved at spawn would go stale if a host added
/// a layer later (which `PlatformerPresentationPlugin`'s doc allows).
fn without_view_layers(layers: &RenderLayers) -> RenderLayers {
    let mut base = layers.clone();
    for layer in layers.iter() {
        if PrivateCameraLayer::LocalView.contains(layer) {
            base = base.without(layer);
        }
    }
    base
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambition_platformer2d_shared_tangle::camera_layers::PARALLAX_BACKGROUND_LAYER;
    use ambition_sim_view::{LocalView, LocalViewId, PresentedForView, PresentsView};
    use bevy::ecs::system::RunSystemOnce as _;

    /// What a host composes onto its main camera before any of this runs.
    fn authored_camera_layers() -> RenderLayers {
        RenderLayers::layer(0).with(PARALLAX_BACKGROUND_LAYER)
    }

    fn mask(world: &World, entity: Entity) -> RenderLayers {
        world
            .entity(entity)
            .get::<RenderLayers>()
            .cloned()
            .unwrap_or_default()
    }

    /// The renderer's own rule. `check_visibility` reads each side's mask,
    /// defaults a missing one to layer 0, and draws the entity in that view when
    /// the masks intersect. So these assertions are about the picture.
    fn camera_draws(world: &World, camera: Entity, entity: Entity) -> bool {
        mask(world, camera).intersects(&mask(world, entity))
    }

    struct TwoViews {
        world: World,
        /// In spawn order. `cameras[i]` presents `presented[i]`.
        cameras: [Entity; 2],
        presented: [Entity; 2],
        /// Plate and outline child, keyed to `presented[i]`.
        plates: [Entity; 2],
        outlines: [Entity; 2],
        /// A room sprite that belongs to no view: the shared world both observers
        /// see.
        scenery: Entity,
    }

    /// One simulation, two views, two cameras, one per-view projection each.
    ///
    /// `first_presents_lower` is the only difference between runs: it swaps
    /// which view each camera names, and keeps spawn order, entity ids, and
    /// every other value.
    fn two_views(first_presents_lower: bool) -> TwoViews {
        let mut world = World::new();
        let lower = world.spawn((LocalView, LocalViewId(0))).id();
        let upper = world.spawn((LocalView, LocalViewId(1))).id();

        let presented = if first_presents_lower {
            [lower, upper]
        } else {
            [upper, lower]
        };
        let cameras = presented.map(|view| {
            world
                .spawn((MainCamera, authored_camera_layers(), PresentsView(view)))
                .id()
        });

        let mut outlines = [Entity::PLACEHOLDER; 2];
        let plates = [0usize, 1].map(|slot| {
            let plate = world.spawn(PresentedForView(presented[slot])).id();
            // A nameplate's outline copies are children with their own text.
            let outline = world.spawn(ChildOf(plate)).id();
            outlines[slot] = outline;
            plate
        });
        let scenery = world.spawn_empty().id();

        TwoViews {
            world,
            cameras,
            presented,
            plates,
            outlines,
            scenery,
        }
    }

    /// A portal window kept to one view (`PortalWindowFor`, V1) is drawn by
    /// that view's camera alone; when it is no longer kept, it returns to the
    /// window layer and both cameras draw it. The control is a window kept to
    /// no view: both cameras draw it throughout.
    #[cfg(feature = "portal_render")]
    /// A portal capture is no view. It sees the room's own card, and not each
    /// view's plate.
    #[test]
    fn a_capture_draws_the_scenery_that_a_split_keeps_to_one_view() {
        let mut split = two_views(true);
        let card = split.world.spawn((PresentedForView(split.presented[0]), SeenByCaptures)).id();
        let piece = split.world.spawn(ChildOf(card)).id();
        let capture = split.world.spawn(RenderLayers::layer(0).with(captured_projection_layer(None))).id();
        split.world.run_system_once(isolate_per_view_projections).expect("the pass reads only the fixture");
        for drawn in [card, piece] {
            assert!(camera_draws(&split.world, capture, drawn), "the portal shows no scenery");
            assert!(camera_draws(&split.world, split.cameras[0], drawn));
            assert!(!camera_draws(&split.world, split.cameras[1], drawn), "the other view draws its own copy");
        }
        assert!(!camera_draws(&split.world, capture, split.plates[0]), "a plate is one player's");
    }

    #[test]
    fn a_portal_window_kept_to_one_view_is_drawn_by_that_views_camera_alone() {
        use ambition_portal2d_presentation::{PortalConeMesh, PortalWindowFor};
        let mut fixture = two_views(true);
        let window_layers = RenderLayers::layer(PORTAL_WINDOW_RENDER_LAYER);
        for camera in fixture.cameras {
            let authored = mask(&fixture.world, camera).with(PORTAL_WINDOW_RENDER_LAYER);
            fixture.world.entity_mut(camera).insert(authored);
        }
        let kept = fixture
            .world
            .spawn((PortalConeMesh, window_layers.clone(), PortalWindowFor(fixture.presented[0])))
            .id();
        let shared = fixture.world.spawn((PortalConeMesh, window_layers.clone())).id();
        let pass = |world: &mut World| {
            world.run_system_once(present_portal_windows_for_their_views).expect("the mapping runs");
            world.run_system_once(isolate_per_view_projections).expect("the isolation pass runs");
        };
        pass(&mut fixture.world);
        let [first, second] = fixture.cameras;
        let world = &fixture.world;
        assert!(camera_draws(world, first, kept), "the window's own view draws it");
        assert!(!camera_draws(world, second, kept), "the other view does not");
        assert!(camera_draws(world, first, shared) && camera_draws(world, second, shared), "control");

        fixture.world.entity_mut(kept).remove::<PortalWindowFor>();
        pass(&mut fixture.world);
        let world = &fixture.world;
        assert_eq!(mask(world, kept), window_layers, "back on the window layer");
        assert!(world.get::<PresentedForView>(kept).is_none());
        assert!(camera_draws(world, first, kept) && camera_draws(world, second, kept));
    }

    /// Each camera draws its own view's projections and not the other's.
    ///
    /// The shared world is checked too. Showing each camera nothing would also
    /// isolate the views; both cameras must still draw the room.
    ///
    /// The second run swaps only the two `PresentsView` links, and the cameras
    /// must swap too. An implementation keyed on camera iteration order, or on
    /// `LocalViewId` as a bit, fails that run.
    #[test]
    fn each_camera_draws_only_the_projections_of_the_view_it_names() {
        for first_presents_lower in [true, false] {
            let mut fixture = two_views(first_presents_lower);
            fixture
                .world
                .run_system_once(isolate_per_view_projections)
                .expect("the isolation pass reads only components the fixture spawns");
            let world = &fixture.world;

            for own in [0usize, 1] {
                let other = 1 - own;
                let camera = fixture.cameras[own];
                assert!(
                    camera_draws(world, camera, fixture.plates[own]),
                    "camera {camera:?} presents view {:?} and must draw that view's \
                     own plate; presenting a view whose projections it cannot see \
                     is an empty picture, not an isolated one",
                    fixture.presented[own]
                );
                assert!(
                    camera_draws(world, camera, fixture.outlines[own]),
                    "a plate's outline children must follow the plate: `RenderLayers` \
                     does not inherit, so leaving them behind draws every outline in \
                     both cameras while the text moves"
                );
                assert!(
                    !camera_draws(world, camera, fixture.plates[other]),
                    "camera {camera:?} presents view {:?} and must NOT draw view \
                     {:?}'s plate — that copy was placed and faded for a different \
                     observer",
                    fixture.presented[own],
                    fixture.presented[other]
                );
                assert!(
                    !camera_draws(world, camera, fixture.outlines[other]),
                    "the other view's outline copies leak exactly like its text does"
                );
                assert!(
                    camera_draws(world, camera, fixture.scenery),
                    "both observers are looking at ONE room: isolating the per-view \
                     projections must not take the world away from either camera"
                );
            }
        }
    }

    /// A one-view composition is left exactly as it was.
    ///
    /// Every shipped composition is single-view, so the mechanism must cost
    /// nothing there: no new component on a projection, and the camera's layers
    /// unchanged. Moving single-view labels to a private layer would look right
    /// in the main camera but drop them from every portal capture.
    #[test]
    fn a_single_view_composition_is_untouched() {
        let mut world = World::new();
        let view = world.spawn((LocalView, LocalViewId(0))).id();
        let camera = world
            .spawn((MainCamera, authored_camera_layers(), PresentsView(view)))
            .id();
        let plate = world.spawn(PresentedForView(view)).id();
        let outline = world.spawn(ChildOf(plate)).id();

        world
            .run_system_once(isolate_per_view_projections)
            .expect("the isolation pass reads only components the fixture spawns");

        assert!(
            !world.entity(plate).contains::<RenderLayers>(),
            "a single-view projection must not acquire a visibility mask it has \
             nothing to be hidden from"
        );
        assert!(
            !world.entity(outline).contains::<RenderLayers>(),
            "nor may its children"
        );
        assert_eq!(
            mask(&world, camera),
            authored_camera_layers(),
            "the host composed these layers; a single view gives the pass nothing \
             to add and nothing to take away"
        );
    }

    /// A projection that rests on a private layer returns to it, not to layer 0.
    ///
    /// The room's parallax panels are on `PARALLAX_BACKGROUND_LAYER` so the portal
    /// capture cameras do not draw them (a capture rig's eye would sample the
    /// wrong background). They are per-view projections because a panel's
    /// transform and size depend on its camera.
    ///
    /// The collapse cannot be derived. While isolating, the mask is
    /// `none().with(band)` with nothing of the spawner's choice left, so a derived
    /// resting layer would send the backdrop to layer 0 and every portal capture
    /// would draw it.
    #[test]
    fn a_projection_with_private_resting_layers_returns_to_them_when_the_split_collapses() {
        let mut world = World::new();
        let lower = world.spawn((LocalView, LocalViewId(0))).id();
        let upper = world.spawn((LocalView, LocalViewId(1))).id();
        for view in [lower, upper] {
            world.spawn((MainCamera, authored_camera_layers(), PresentsView(view)));
        }
        // A backdrop panel per view, each declaring its resting layer.
        let panels = [lower, upper].map(|view| {
            world
                .spawn((
                    PresentedForView(view),
                    RenderLayers::layer(PARALLAX_BACKGROUND_LAYER),
                    ProjectionRestingLayers(RenderLayers::layer(PARALLAX_BACKGROUND_LAYER)),
                ))
                .id()
        });
        // An ordinary plate, which rests on the world layer and must not be
        // affected.
        let plate = world.spawn(PresentedForView(lower)).id();

        world
            .run_system_once(isolate_per_view_projections)
            .expect("the isolation pass reads only components the fixture spawns");

        // Non-vacuity: the split must really move the panels, or the collapse
        // below proves nothing.
        assert_ne!(
            mask(&world, panels[0]),
            mask(&world, panels[1]),
            "two views must put their backdrops on two different bands, or the \
             two cameras draw both panels and there is no split screen"
        );
        assert!(
            !mask(&world, panels[0]).intersects(&RenderLayers::layer(PARALLAX_BACKGROUND_LAYER)),
            "while isolating, a panel may NOT stay on the shared parallax layer: \
             every main camera renders it, so both views would draw both panels"
        );

        // The second view retires with its whole set, as the mirror despawns
        // it.
        world.entity_mut(upper).despawn();
        world.entity_mut(panels[1]).despawn();
        world
            .run_system_once(isolate_per_view_projections)
            .expect("the isolation pass reads only components the fixture spawns");

        assert_eq!(
            mask(&world, panels[0]),
            RenderLayers::layer(PARALLAX_BACKGROUND_LAYER),
            "one view again means the panel's OWN resting layer again — layer 0 \
             here would hand the backdrop to every portal capture camera, which \
             is the eye it was put on a private layer to stay out of"
        );
        assert_eq!(
            mask(&world, plate),
            RenderLayers::default(),
            "a projection that declares no resting layers still rests on the \
             world layer, so nothing about the ordinary case moved"
        );
    }

    /// A retired view leaves the survivor reset, not stripped: the remaining
    /// projection keeps its `RenderLayers`, set back to the default.
    #[test]
    fn collapsing_to_one_view_resets_the_layer_rather_than_removing_it() {
        let mut fixture = two_views(true);
        fixture
            .world
            .run_system_once(isolate_per_view_projections)
            .expect("the isolation pass reads only components the fixture spawns");
        assert!(
            fixture
                .world
                .entity(fixture.plates[0])
                .contains::<RenderLayers>(),
            "the two-view phase must actually have isolated something, or the \
             collapse below proves nothing"
        );

        // The second view goes away with its whole projection set, as a
        // retirement despawns it.
        fixture.world.entity_mut(fixture.presented[1]).despawn();
        fixture.world.entity_mut(fixture.plates[1]).despawn();
        fixture
            .world
            .run_system_once(isolate_per_view_projections)
            .expect("the isolation pass reads only components the fixture spawns");

        let survivor = fixture.plates[0];
        assert!(
            fixture.world.entity(survivor).contains::<RenderLayers>(),
            "the surviving projection must be RESET, never stripped"
        );
        assert_eq!(
            mask(&fixture.world, survivor),
            RenderLayers::default(),
            "one view again means the world layer again"
        );
        assert_eq!(
            mask(&fixture.world, fixture.cameras[0]),
            authored_camera_layers(),
            "and the camera is back to exactly the layers its host composed"
        );
        assert!(
            camera_draws(&fixture.world, fixture.cameras[0], survivor),
            "the survivor is drawn by the remaining camera"
        );
    }

    /// View half, cut V3: each camera draws only the live room its view
    /// frames. Two live rooms, two views (one frames #0, one #1), two cameras.
    /// A sprite in each room, the second with a child, and an unstamped
    /// sprite. Each camera draws its own room's sprite and the unstamped one,
    /// and not the other room's; the child goes with its parent. When #1 is
    /// no longer live, every entity is back on the world layer and both
    /// cameras draw all of it. The control: one live room bands nothing.
    #[test]
    fn each_camera_draws_only_the_live_room_its_view_frames() {
        use ambition_platformer2d_shared_tangle::lifecycle::{InRoomInstance, LiveRoomInstance, RoomInstanceRoot};
        let first = LiveRoomInstance::ACTIVATION;
        let second = first.next();
        let mut world = World::new();
        let roots = [first, second].map(|room| world.spawn((RoomInstanceRoot, room)).id());
        let views = [first, second].map(|room| {
            world
                .spawn((
                    LocalView,
                    LocalViewId(if room == first { 0 } else { 1 }),
                    ambition_sim_view::camera_snapshot::ResolvedCameraSnapshot(Some(
                        ambition_sim_view::camera_snapshot::ResolvedCameraFrame {
                            snapshot: Default::default(),
                            follow_world: Default::default(),
                            room,
                        },
                    )),
                ))
                .id()
        });
        let cameras = views.map(|view| world.spawn((MainCamera, authored_camera_layers(), PresentsView(view))).id());
        let in_first = world.spawn(InRoomInstance(first)).id();
        let in_second = world.spawn(InRoomInstance(second)).id();
        let child = world.spawn(ChildOf(in_second)).id();
        let shared = world.spawn_empty().id();

        world.run_system_once(isolate_live_rooms).expect("the pass runs");
        let draws = |world: &World| {
            cameras.map(|camera| [in_first, in_second, child, shared].map(|entity| camera_draws(world, camera, entity)))
        };
        assert_eq!(
            draws(&world),
            [[true, false, false, true], [false, true, true, true]],
            "a camera drew another live room, or not its own"
        );

        world.entity_mut(roots[1]).despawn();
        world.run_system_once(isolate_live_rooms).expect("the pass runs");
        assert_eq!(draws(&world), [[true; 4]; 2], "one live room again, and a camera does not draw all of it");
        assert_eq!(
            [mask(&world, cameras[0]), mask(&world, in_second), mask(&world, child)],
            [authored_camera_layers(), RenderLayers::default(), RenderLayers::default()],
            "a mask did not return to the world layer"
        );
    }

    /// A3: a camera draws the through-portal windows of the live room its
    /// view frames, and of no other live room.
    ///
    /// A window mesh is not on the world layer. It is on the window layer,
    /// which each main camera draws, and on the layer of its own portal. Two
    /// live rooms, a view and a camera for each, a window stamped into each
    /// room, a window with no stamp, and a window of a room that is no longer
    /// live. Before this pass moved the window layer, each camera drew the
    /// window of the other room: live rooms share one coordinate space.
    ///
    /// A window must not go on the band of its room: the capture of a window
    /// adds that band to see the room, and would then capture its own window.
    ///
    /// The control is one live room: each window is on the window layer as
    /// it was authored, and each camera draws all of them.
    #[test]
    fn each_camera_draws_only_the_windows_of_the_live_room_its_view_frames() {
        use ambition_platformer2d_shared_tangle::camera_layers::{live_room_render_layer, PORTAL_WINDOW_RENDER_LAYER};
        use ambition_platformer2d_shared_tangle::lifecycle::{InRoomInstance, LiveRoomInstance, RoomInstanceRoot};
        // The layer of one portal's own window, as the portal renderer has it.
        const OWN_PORTAL: usize = 520;
        let window = || RenderLayers::layer(PORTAL_WINDOW_RENDER_LAYER).with(OWN_PORTAL);
        let first = LiveRoomInstance::ACTIVATION;
        let second = first.next();
        let gone = second.next();
        let mut world = World::new();
        let roots = [first, second].map(|room| world.spawn((RoomInstanceRoot, room)).id());
        let views = [first, second].map(|room| {
            world
                .spawn((
                    LocalView,
                    LocalViewId(if room == first { 0 } else { 1 }),
                    ambition_sim_view::camera_snapshot::ResolvedCameraSnapshot(Some(
                        ambition_sim_view::camera_snapshot::ResolvedCameraFrame {
                            snapshot: Default::default(),
                            follow_world: Default::default(),
                            room,
                        },
                    )),
                ))
                .id()
        });
        // The cameras as the host composes them when portals are drawn.
        let cameras = views.map(|view| {
            world
                .spawn((MainCamera, authored_camera_layers().with(PORTAL_WINDOW_RENDER_LAYER), PresentsView(view)))
                .id()
        });
        let of_first = world.spawn((InRoomInstance(first), window())).id();
        let of_second = world.spawn((InRoomInstance(second), window())).id();
        let no_stamp = world.spawn(window()).id();
        let of_gone = world.spawn((InRoomInstance(gone), window())).id();
        let windows = [of_first, of_second, no_stamp, of_gone];

        world.run_system_once(isolate_live_rooms).expect("the pass runs");
        let draws = |world: &World| cameras.map(|camera| windows.map(|window| camera_draws(world, camera, window)));
        assert_eq!(
            draws(&world),
            [[true, false, true, false], [false, true, true, false]],
            "(the camera of the first room, of the second) x (the window of the first room, of the second, \
             with no stamp, of a room that is not live)"
        );
        // What a capture of each room renders: the world layer and the band
        // of its room. It must draw no window by that.
        for (ordinal, _) in roots.iter().enumerate() {
            let capture = RenderLayers::layer(0).with(live_room_render_layer(ordinal));
            for window in [of_first, of_second, of_gone] {
                assert!(
                    !capture.intersects(&mask(&world, window)),
                    "a capture of room {ordinal} draws a window by the band of its room: {:?}",
                    mask(&world, window)
                );
            }
        }
        assert!(
            windows.iter().all(|window| mask(&world, *window).intersects(&RenderLayers::none().with(OWN_PORTAL))),
            "a window lost the layer of its own portal"
        );

        world.entity_mut(roots[1]).despawn();
        world.run_system_once(isolate_live_rooms).expect("the pass runs");
        assert_eq!(draws(&world), [[true; 4]; 2], "one live room: each camera draws each window");
        assert_eq!(
            windows.map(|entity| mask(&world, entity)),
            [window(), window(), window(), window()],
            "a window did not return to the window layer"
        );
        assert_eq!(
            mask(&world, cameras[0]),
            authored_camera_layers().with(PORTAL_WINDOW_RENDER_LAYER),
            "the camera did not return to the layers its host composed"
        );
    }

    /// An entity of a room that is no longer live is drawn by no camera while
    /// two rooms are live. Alice replays the hub beside Bob's room: the
    /// replay's trail is written for the hub instance it replaces (#0), and
    /// the trail's particles outlive it. Bob's room (#1) and the new hub (#2)
    /// are live. The control is a particle of a live room, which its own
    /// view's camera draws. When one live room is left nothing is banded, and
    /// the retired particle is back on the world layer.
    #[test]
    fn an_entity_of_a_room_that_is_no_longer_live_is_drawn_by_no_camera() {
        use ambition_platformer2d_shared_tangle::lifecycle::{InRoomInstance, LiveRoomInstance, RoomInstanceRoot};
        let replaced = LiveRoomInstance::ACTIVATION;
        let bobs = replaced.next();
        let rebuilt = bobs.next();
        let mut world = World::new();
        let roots = [bobs, rebuilt].map(|room| world.spawn((RoomInstanceRoot, room)).id());
        let views = [rebuilt, bobs].map(|room| {
            world
                .spawn((
                    LocalView,
                    LocalViewId(if room == rebuilt { 0 } else { 1 }),
                    ambition_sim_view::camera_snapshot::ResolvedCameraSnapshot(Some(
                        ambition_sim_view::camera_snapshot::ResolvedCameraFrame {
                            snapshot: Default::default(),
                            follow_world: Default::default(),
                            room,
                        },
                    )),
                ))
                .id()
        });
        let cameras = views.map(|view| world.spawn((MainCamera, authored_camera_layers(), PresentsView(view))).id());
        let trail = world.spawn(InRoomInstance(replaced)).id();
        let spark = world.spawn(ChildOf(trail)).id();
        let arrival = world.spawn(InRoomInstance(rebuilt)).id();

        world.run_system_once(isolate_live_rooms).expect("the pass runs");
        let draws = |world: &World| {
            cameras.map(|camera| [trail, spark, arrival].map(|entity| camera_draws(world, camera, entity)))
        };
        assert_eq!(
            draws(&world),
            [[false, false, true], [false, false, false]],
            "(Alice's camera, Bob's camera) x (the replaced room's trail, its child, the new room's arrival)"
        );

        world.entity_mut(roots[0]).despawn();
        world.run_system_once(isolate_live_rooms).expect("the pass runs");
        assert_eq!(draws(&world), [[true; 3]; 2], "one live room bands nothing");
        assert_eq!(
            [mask(&world, trail), mask(&world, spark)],
            [RenderLayers::default(), RenderLayers::default()],
            "the retired room's mask did not return to the world layer"
        );
    }
}
