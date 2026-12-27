//! Presentation half of the follow camera.
//!
//! The resolve (zoom policy, camera zones, target easing, blink
//! interpolation, clamping; the `CameraEaseState` write) belongs to the
//! observation seam ([`ambition_sim_view::camera_snapshot::CameraObservationPlugin`]),
//! which publishes one [`ResolvedCameraSnapshot`] per rendered frame. This
//! module only (a) applies presentation-only deltas (portal camera
//! continuity, shake) to a copy of the snapshot, and (b) writes the Bevy
//! camera transform and projection. Render never mutates sim camera state.
//!
//! Per frame, not per tick: the simulation produces world facts, and where
//! the camera looks is presentation.
//!
//! The observer facts the resolver reads (`CameraViewport`,
//! `CameraScreenFraming`) are published by
//! `ambition_platformer2d_host::gameplay_presentation`: they describe the
//! physical display and the active presentation profile. Render does not
//! select policy.

#[cfg(feature = "portal_render")]
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use super::primitives::PlayerVisual;
use ambition_sim_view::camera_snapshot::{CameraPresentationInputs, ResolvedCameraSnapshot};
// Only the portal publisher creates a chart transit; without that feature
// the import is unused and `-D warnings` fails.
#[cfg(feature = "portal_render")]
use ambition_sim_view::camera_snapshot::CameraChartTransit;
use ambition_sim_view::LocalView;

pub(super) mod coverage;
#[cfg(feature = "portal_render")]
mod portal_windows;
#[cfg(feature = "portal_render")]
pub(super) use portal_windows::publish_portal_window_views;

// Re-exported from `ambition_sim_view`; see that module for why it is
// per-view state.
pub use ambition_sim_view::CameraViewState;

#[cfg(feature = "portal_render")]
#[derive(SystemParam)]
pub struct PortalCameraContinuityParams<'w, 's> {
    transit: ambition_portal2d_presentation::PortalCameraTransit<'w>,
    /// Each view's own anchor.
    states: Query<'w, 's, &'static mut ambition_portal2d_presentation::PortalCameraContinuityState>,
    host_view: Option<ResMut<'w, ambition_portal2d_presentation::PortalCameraContinuityHostView>>,
    /// The same sample for each view: a through-portal window is clipped to
    /// the camera that draws it, and is captured for that camera.
    observer_views: Option<ResMut<'w, ambition_portal2d_presentation::PortalObserverViews>>,
}

/// Pass the portal-continuity facts the resolver needs (the clamp pad and
/// the chart rotation) into its generic inputs before this tick's resolve.
///
/// Same-frame: a post-resolve copy would lag the pad one frame and step the
/// camera when the transit clears. A rotation-aware clamp needs the roll as
/// an input, and the composition rule ([`presented_roll_radians`]) needs the
/// base observer roll, which is known here.
#[cfg(feature = "portal_render")]
pub fn publish_portal_camera_clamp(
    transit: ambition_portal2d_presentation::PortalCameraTransit,
    // One row per local view, with the view's own anchor.
    mut views: Query<
        (
            &ResolvedCameraSnapshot,
            &mut CameraPresentationInputs,
            Option<&ambition_portal2d_presentation::PortalCameraContinuityState>,
        ),
        With<LocalView>,
    >,
) {
    for (resolved, mut presentation, state) in &mut views {
        // The rule of the room this view frames (portal R6/PV1).
        let enabled = transit.mode_in(resolved.frame().map(|frame| frame.room))
            == Some(ambition_portal2d_presentation::PortalCameraTransitMode::Continuous);
        let clamp_center = enabled.then(|| state.and_then(|s| s.clamp_padding_center_world)).flatten();
        let crossing = enabled
            .then(|| state.filter(|s| s.active_weight() > 0.0).map(|s| s.roll_radians))
            .flatten();
        presentation.extra_clamp_center_world = clamp_center;
        presentation.chart_transit = crossing.map(|chart_roll_radians| CameraChartTransit {
            chart_roll_radians,
            observer_roll_at_entry: match presentation.chart_transit {
                // Already crossing: keep the roll adopted when it began.
                Some(active) => active.observer_roll_at_entry,
                // Rising edge: this view's last resolved roll is its base roll.
                // An unframed view has no roll, so zero is used explicitly
                // (not through a `Default` frame).
                None => resolved
                    .frame()
                    .map_or(0.0, |frame| frame.snapshot.rotation_radians),
            },
        });
    }
}

/// The camera stage: [`present_view_frames`] then
/// [`apply_view_frames_to_2d_cameras`], chained.
///
/// A system that supplies framing inputs runs before this set. A system that
/// reads a placed camera runs after it. A capture can set the presented
/// frame between its publication and the camera adapters.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ViewCameraSet;

/// The camera stage's systems, chained in [`ViewCameraSet`].
pub fn view_camera_presentation() -> bevy::ecs::schedule::ScheduleConfigs<bevy::ecs::system::ScheduleSystem> {
    (present_view_frames, apply_view_frames_to_2d_cameras)
        .chain()
        .in_set(ViewCameraSet)
}

/// One view's presented framing: the resolved snapshot with the
/// presentation-only deltas (portal continuity, shake, finishing zoom)
/// applied, and the gameplay-to-Bevy axis conversion done.
///
/// It names no renderer. A renderer's adapter applies it to the camera that
/// renderer realizes for the view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PresentedViewFrame {
    /// The live room the frame is in.
    pub room: ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance,
    /// The view's centre on the Bevy XY plane, with the shake applied.
    pub plane_center: Vec2,
    /// The view's roll about the plane normal.
    pub roll_radians: f32,
    /// World units per pixel, with the finishing zoom applied.
    pub orthographic_scale: f32,
}

pub(super) const REFERENCE_FOV_DEGREES: f32 = 22.0;
#[cfg(feature = "card_view")]
pub(super) const REFERENCE_LENS_DISTANCE: f32 = 1000.0;
pub(super) const PERSPECTIVE_NEAR: f32 = 1.0;

/// Eye distance for a play-plane height and a vertical field of view.
pub(super) fn perspective_eye_distance(height: f32, fov_degrees: f32) -> f32 {
    height / (2.0 * (fov_degrees.to_radians() * 0.5).tan())
}

/// This frame's [`PresentedViewFrame`] of each presented view.
///
/// Rebuilt every run of [`present_view_frames`]. A view that is not framed
/// this frame has no entry, so its cameras hold where they are.
#[derive(Resource, Default, Debug)]
pub struct PresentedViewFrames(Vec<(Entity, PresentedViewFrame)>);

impl PresentedViewFrames {
    /// Each view that was framed this frame.
    pub fn iter(&self) -> impl Iterator<Item = (Entity, &PresentedViewFrame)> {
        self.0.iter().map(|(view, frame)| (*view, frame))
    }

    /// The frame of `view`, when it was framed this frame.
    pub fn of(&self, view: Entity) -> Option<&PresentedViewFrame> {
        self.0.iter().find(|(entity, _)| *entity == view).map(|(_, frame)| frame)
    }

    /// Get the current frame so a capture can set its center, roll, and scale.
    pub fn of_mut(&mut self, view: Entity) -> Option<&mut PresentedViewFrame> {
        self.0.iter_mut().find(|(entity, _)| *entity == view).map(|(_, frame)| frame)
    }

    /// Frames for a test that has no camera stage.
    #[cfg(test)]
    pub(crate) fn of_views(frames: Vec<(Entity, PresentedViewFrame)>) -> Self {
        Self(frames)
    }
}

/// Present the sim-resolved camera snapshot of each view some gameplay camera
/// presents, once per view, with the presentation-only deltas (portal camera
/// continuity, shake, finishing zoom) applied to a copy.
pub fn present_view_frames(
    mut views: Query<
        (
            Entity,
            &ResolvedCameraSnapshot,
            &mut CameraPresentationInputs,
            // The view's own diagnostics.
            &mut CameraViewState,
        ),
        With<LocalView>,
    >,
    // A view is placed by the geometry of its frame's own live room. A
    // sole-room read does not run while two rooms are live.
    rooms: ambition_platformer2d_shared_tangle::lifecycle::LiveRoomOf<
        ambition_platformer2d_core::RoomGeometry,
    >,
    shake: Res<ambition_camera_presentation::CameraShakeState>,
    // Required, not `Option<Res<..>>`. An `Option` would keep test fixtures
    // passing and silently disable the finish zoom in production if the
    // registration were dropped. `shake` above is already a required `Res`,
    // so a host missing this would already fail on `CameraShakeState`.
    finish_zoom: Res<ambition_camera_presentation::FinishZoomState>,
    finish_zoom_tuning: Res<ambition_platformer2d_shared_tangle::camera_ease::FinishZoomTuning>,
    #[cfg(feature = "portal_render")] mut portal_continuity: PortalCameraContinuityParams,
    // Every gameplay camera, whatever renders it: a view is framed when
    // some camera presents it. `With<MainCamera>`, not `With<Camera2d>`: the
    // portal view-cone renderer spawns offscreen capture `Camera2d`s.
    cameras: Query<
        Option<&ambition_sim_view::PresentsView>,
        With<ambition_platformer2d_shared_tangle::camera_layers::MainCamera>,
    >,
    mut frames: ResMut<PresentedViewFrames>,
    mut presented: Local<Vec<Entity>>,
) {
    frames.0.clear();
    // The binding rule is in `ambition_sim_view::ViewsOnHand`, shared with
    // the viewport applier, the camera adapters and the draw-side lookup, so
    // all of them agree on which view a camera is for.
    let on_hand = ambition_sim_view::ViewsOnHand::survey(views.iter().map(|(view, ..)| view));

    // A view that is gone has no camera sample.
    #[cfg(feature = "portal_render")]
    if let Some(observer_views) = portal_continuity.observer_views.as_deref_mut() {
        observer_views.retain(|observer| views.contains(observer));
    }

    // Each presented view once, in camera order: two cameras on one view
    // present one frame, and the view's portal anchor steps once.
    presented.clear();
    for link in &cameras {
        let Some(view_entity) = on_hand.presented_by(link.copied()) else {
            continue;
        };
        if !presented.contains(&view_entity) {
            presented.push(view_entity);
        }
    }

    for &view_entity in presented.iter() {
        let Ok((_, resolved, mut presentation, mut view_state)) = views.get_mut(view_entity) else {
            bevy::log::error_once!(
                "a camera presents view {view_entity:?}, which is not a local view"
            );
            continue;
        };
        // An unframed view is not presented; do not move its cameras to a
        // default frame.
        let Some(frame) = resolved.frame() else {
            continue;
        };
        let Some(world) = rooms.in_room(frame.room) else {
            continue;
        };
        // Presentation deltas apply to a copy; the resolved snapshot is
        // read-only here.
        #[cfg_attr(not(feature = "portal_render"), allow(unused_mut))]
        let mut snapshot = frame.snapshot.clone();
        #[cfg(feature = "portal_render")]
        let follow_world = frame.follow_world;

        #[cfg(not(feature = "portal_render"))]
        {
            // Without portal continuity nothing writes these; keep them clear so a
            // stale pad or roll cannot remain across feature configs.
            *presentation = CameraPresentationInputs::default();
        }
        #[cfg(feature = "portal_render")]
        let _ = &mut presentation; // written pre-resolve by publish_portal_camera_clamp

        // Portal camera continuity: this view's own anchor. The one
        // `HostView` resource is the last view's sample; each view's own is
        // in `PortalObserverViews`.
        #[cfg(feature = "portal_render")]
        {
            let portal_continuity_enabled = portal_continuity.transit.mode_in(Some(frame.room))
                == Some(ambition_portal2d_presentation::PortalCameraTransitMode::Continuous);
            let ordinary_center_world = snapshot.center_world;
            let portal_clamp_padding_still_needed =
                (ordinary_center_world - snapshot.unpadded_center_world).length() > 0.5;

            if let Ok(mut portal_state) = portal_continuity.states.get_mut(view_entity) {
                if portal_continuity_enabled {
                    let weight = portal_state.active_weight();
                    if weight > 0.0 && !snapshot.director_applied {
                        let screen_offset =
                            portal_state.body_screen_offset_world.unwrap_or(Vec2::ZERO);
                        snapshot.center_world = follow_world - screen_offset;
                        portal_state.target_camera_world = Some(snapshot.center_world);
                    } else if weight == 0.0 && !portal_clamp_padding_still_needed {
                        portal_state.clear_clamp_padding();
                    }
                    // `publish_portal_camera_clamp` gives both facts to the resolve,
                    // so `snapshot.rotation_radians` already has the composed
                    // answer.
                } else {
                    portal_state.clear();
                }
            }
            if let Some(host_view) = portal_continuity.host_view.as_deref_mut() {
                host_view.capture(
                    snapshot.center_world,
                    ordinary_center_world,
                    snapshot.target_world,
                    snapshot.visible_view,
                    snapshot.rotation_radians,
                    snapshot.active_camera_zones,
                    snapshot.active_camera_zone.clone(),
                );
            }
            // The same sample, for this view. The resource above is one, and
            // with two views the last writer wins; the windows of a room are
            // made for the view that frames it.
            if let Some(observer_views) = portal_continuity.observer_views.as_deref_mut() {
                observer_views.of_mut(view_entity).capture(
                    snapshot.center_world,
                    ordinary_center_world,
                    snapshot.target_world,
                    snapshot.visible_view,
                    snapshot.rotation_radians,
                    snapshot.active_camera_zones,
                    snapshot.active_camera_zone.clone(),
                );
            }
            if let Ok(mut portal_state) = portal_continuity.states.get_mut(view_entity) {
                portal_state.last_host_camera_world = Some(snapshot.center_world);
            }
        }

        *view_state = CameraViewState::from(&snapshot);

        // The gameplay-to-Bevy axis conversion, once: gameplay y grows down
        // from the room's top-left corner; the Bevy plane is centred on the
        // room with y up.
        let plane = Vec2::new(
            snapshot.center_world.x - world.0.size.x * 0.5,
            world.0.size.y * 0.5 - snapshot.center_world.y,
        );
        // The shake of the room this view frames (ISL-1b).
        let shake_offset = shake.offset_in(Some(frame.room));
        frames.0.push((
            view_entity,
            PresentedViewFrame {
                room: frame.room,
                plane_center: plane + shake_offset,
                roll_radians: snapshot.rotation_radians,
                // The finishing zoom is applied here only. `snapshot.orthographic_scale`
                // comes from a policy that floors at 1.0 (`CameraZoneSpec::effective_zoom`
                // and `camera_snapshot`'s `target_scale`), because the design view is a
                // readability floor. A finishing zoom goes below it, so it is applied to
                // the presented projection, like shake to the presented transform.
                // `scale_factor` is 1.0 when idle. The zoom of the room this view
                // frames (ISL-1b).
                orthographic_scale: snapshot.orthographic_scale
                    * finish_zoom.scale_factor_in(Some(frame.room), *finish_zoom_tuning),
            },
        ));
    }
}

/// The 2D renderer's adapter: place each `Camera2d` gameplay camera at the
/// presented frame of the view it presents.
///
/// Only this adapter writes a 2D camera, and it writes no other kind; a
/// camera of another renderer is placed by that renderer's adapter from the
/// same [`PresentedViewFrames`].
pub fn apply_view_frames_to_2d_cameras(
    frames: Res<PresentedViewFrames>,
    views: Query<Entity, With<LocalView>>,
    mut cameras: Query<
        (
            &mut Transform,
            &mut Projection,
            Option<&ambition_sim_view::PresentsView>,
        ),
        (
            With<ambition_platformer2d_shared_tangle::camera_layers::MainCamera>,
            With<Camera2d>,
            Without<PlayerVisual>,
        ),
    >,
) {
    if frames.0.is_empty() {
        return;
    }
    let on_hand = ambition_sim_view::ViewsOnHand::survey(views.iter());
    for (mut transform, mut projection, link) in &mut cameras {
        let Some(frame) = on_hand
            .presented_by(link.copied())
            .and_then(|view| frames.of(view))
        else {
            continue;
        };
        if let Projection::Orthographic(orthographic) = &mut *projection {
            orthographic.scale = frame.orthographic_scale;
        }
        transform.translation.x = frame.plane_center.x;
        transform.translation.y = frame.plane_center.y;
        transform.rotation = Quat::from_rotation_z(frame.roll_radians);
    }
}

#[cfg(test)]
mod two_views_one_simulation_tests {
    use super::*;
    use ambition_platformer2d_core as ae;
    use ambition_camera_presentation::CameraShakeState;
    use ambition_platformer2d_shared_tangle::camera_layers::MainCamera;
    use ambition_sim_view::camera_snapshot::CameraSnapshot2d;
    use ambition_sim_view::{LocalView, LocalViewId, PresentsView};
    use bevy::ecs::system::RunSystemOnce as _;

    /// The camera stage as the schedule runs it: the view frames, then the
    /// 2D adapter.
    fn run_camera_stage(world: &mut World) -> Result<(), bevy::ecs::system::RunSystemError> {
        world.init_resource::<PresentedViewFrames>();
        world.run_system_once(present_view_frames)?;
        world.run_system_once(apply_view_frames_to_2d_cameras)
    }

    /// 800x600, so the world-to-Bevy flip below is easy to check by hand.
    fn room() -> ae::RoomGeometry {
        ae::RoomGeometry(ae::World::new(
            "two views",
            ae::Vec2::new(800.0, 600.0),
            ae::Vec2::new(50.0, 50.0),
            Vec::new(),
        ))
    }

    /// What the 2D adapter must write on the Bevy transform for a view centred
    /// here: the same flip as production, so the expectation is derived.
    fn expected_translation(center: ae::Vec2) -> Vec2 {
        Vec2::new(center.x - 800.0 * 0.5, 600.0 * 0.5 - center.y)
    }

    fn spawn_view(world: &mut World, id: u8, center: ae::Vec2, ortho: f32) -> Entity {
        spawn_view_in(
            world,
            id,
            center,
            ortho,
            ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance::ACTIVATION,
        )
    }

    fn spawn_view_in(
        world: &mut World,
        id: u8,
        center: ae::Vec2,
        ortho: f32,
        room: ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance,
    ) -> Entity {
        world
            .spawn((
                LocalView,
                LocalViewId(id),
                ResolvedCameraSnapshot(Some(
                    ambition_sim_view::camera_snapshot::ResolvedCameraFrame {
                        snapshot: CameraSnapshot2d {
                            center_world: center,
                            unpadded_center_world: center,
                            orthographic_scale: ortho,
                            ..Default::default()
                        },
                        follow_world: center,
                        room,
                    },
                )),
                CameraPresentationInputs::default(),
                CameraViewState::default(),
            ))
            .id()
    }

    /// One world, one simulation, two views, two cameras. `first_presents_left`
    /// is the only difference between runs: it swaps which view each camera
    /// names, and keeps spawn order, entity ids, and every snapshot value.
    ///
    /// Returns, per camera in spawn order, the transform translation and
    /// orthographic scale the camera stage gave it, plus what each view's own
    /// `CameraViewState` ended up holding.
    fn present(first_presents_left: bool) -> ([(Vec2, f32); 2], [ae::Vec2; 2]) {
        let mut world = World::new();
        ambition_platformer2d_shared_tangle::lifecycle::insert_live_room_component(
            &mut world,
            room(),
        );
        world.init_resource::<CameraShakeState>();
        world.init_resource::<ambition_camera_presentation::FinishZoomState>();
        world.init_resource::<ambition_platformer2d_shared_tangle::camera_ease::FinishZoomTuning>();

        let left = spawn_view(&mut world, 0, ae::Vec2::new(100.0, 200.0), 2.0);
        let right = spawn_view(&mut world, 1, ae::Vec2::new(700.0, 500.0), 0.5);

        let (first, second) = if first_presents_left {
            (left, right)
        } else {
            (right, left)
        };
        let cameras: Vec<Entity> = [first, second]
            .into_iter()
            .map(|view| {
                world
                    .spawn((
                        MainCamera,
                        Camera2d,
                        Transform::default(),
                        Projection::Orthographic(OrthographicProjection::default_2d()),
                        PresentsView(view),
                    ))
                    .id()
            })
            .collect();

        run_camera_stage(&mut world)
            .expect("the camera stage should run: the fixture provides the session world it reads");

        let mut presented = [(Vec2::ZERO, 0.0); 2];
        for (slot, camera) in cameras.into_iter().enumerate() {
            let entity = world.entity(camera);
            let translation = entity
                .get::<Transform>()
                .expect("camera transform")
                .translation;
            let scale = match entity.get::<Projection>().expect("camera projection") {
                Projection::Orthographic(orthographic) => orthographic.scale,
                other => panic!("the fixture spawned an orthographic camera, found {other:?}"),
            };
            presented[slot] = (translation.truncate(), scale);
        }
        let view_states = [left, right].map(|view| {
            world
                .entity(view)
                .get::<CameraViewState>()
                .expect("the view carries its camera state")
                .center_world
        });
        (presented, view_states)
    }

    /// Each main camera presents the view it names, not the first camera's view.
    ///
    /// The test checks values, not only that the cameras differ: each camera is
    /// compared with the framing of the view it names.
    ///
    /// The second run swaps only the two `PresentsView` links, and the cameras
    /// must swap too. A version keyed on camera iteration order fails that run.
    #[test]
    fn each_main_camera_presents_the_view_it_names() {
        let left_expected = (expected_translation(ae::Vec2::new(100.0, 200.0)), 2.0);
        let right_expected = (expected_translation(ae::Vec2::new(700.0, 500.0)), 0.5);
        assert_ne!(
            left_expected, right_expected,
            "the fixture must give the two views genuinely different framings, or \
             nothing below can tell a per-camera resolve from a shared one"
        );

        let (presented, view_states) = present(true);
        assert_eq!(
            presented,
            [left_expected, right_expected],
            "each camera must take the framing of the view its `PresentsView` names; \
             getting {presented:?} means one view's snapshot was applied to both \
             cameras (or the wrong one was)"
        );
        assert_eq!(
            view_states,
            [ae::Vec2::new(100.0, 200.0), ae::Vec2::new(700.0, 500.0)],
            "each view's own `CameraViewState` must be written from ITS OWN \
             snapshot; a shared resolve writes one view's framing into whichever \
             view it resolved and leaves the other at `Default`"
        );

        let (swapped, _) = present(false);
        assert_eq!(
            swapped,
            [right_expected, left_expected],
            "swapping only the two links must swap the two cameras. It did not, so \
             the framing is following camera iteration order and the assertion above \
             was passing for the wrong reason"
        );
    }

    /// A3: the camera sample of each view is recorded for that view.
    ///
    /// A through-portal window is clipped to the camera that draws it and is
    /// captured for that camera. `PortalCameraContinuityHostView` is one
    /// resource, so with two cameras it holds the sample of one of them: the
    /// control, which is why a window cannot be made from it for each view.
    #[cfg(feature = "portal_render")]
    #[test]
    fn the_camera_sample_of_each_view_is_recorded_for_that_view() {
        use ambition_portal2d_presentation::{PortalCameraContinuityHostView, PortalObserverViews};
        let mut world = World::new();
        ambition_platformer2d_shared_tangle::lifecycle::insert_live_room_component(&mut world, room());
        world.init_resource::<CameraShakeState>();
        world.init_resource::<ambition_camera_presentation::FinishZoomState>();
        world.init_resource::<ambition_platformer2d_shared_tangle::camera_ease::FinishZoomTuning>();
        world.init_resource::<PortalCameraContinuityHostView>();
        world.init_resource::<PortalObserverViews>();
        let centers = [ae::Vec2::new(100.0, 200.0), ae::Vec2::new(700.0, 500.0)];
        let views = [spawn_view(&mut world, 0, centers[0], 1.0), spawn_view(&mut world, 1, centers[1], 1.0)];
        for view in views {
            world.spawn((
                MainCamera,
                Camera2d,
                Transform::default(),
                Projection::Orthographic(OrthographicProjection::default_2d()),
                PresentsView(view),
            ));
        }
        run_camera_stage(&mut world).expect("the camera stage runs");
        let recorded = |world: &World| {
            views.map(|view| {
                world
                    .resource::<PortalObserverViews>()
                    .of(Some(view))
                    .map(|sample| sample.current_center_world)
            })
        };
        assert_eq!(recorded(&world), centers.map(Some), "the sample of each view");
        let one = world.resource::<PortalCameraContinuityHostView>().current_center_world;
        assert!(centers.contains(&one), "control: the one resource holds the sample of one camera: {one:?}");

        // A view that is gone has no sample on the next run.
        world.entity_mut(views[1]).despawn();
        run_camera_stage(&mut world).expect("the camera stage runs");
        assert_eq!(recorded(&world), [Some(centers[0]), None]);
    }

    #[cfg(feature = "portal_render")]
    #[test]
    fn a_director_retains_priority_during_portal_transit() {
        use ambition_portal2d_presentation::{
            PortalCameraContinuitySelection, PortalCameraContinuityState,
        };
        let mut world = World::new();
        ambition_platformer2d_shared_tangle::lifecycle::insert_live_room_component(&mut world, room());
        world.init_resource::<CameraShakeState>();
        world.init_resource::<ambition_camera_presentation::FinishZoomState>();
        world.init_resource::<ambition_platformer2d_shared_tangle::camera_ease::FinishZoomTuning>();
        world.init_resource::<PortalCameraContinuitySelection>();
        let center = ae::Vec2::new(400.0, 300.0);
        let view = spawn_view(&mut world, 0, center, 1.0);
        let mut continuity = PortalCameraContinuityState::default();
        continuity.start_screen_anchor(Entity::PLACEHOLDER, center.into(), Vec2::new(40.0, 0.0), 0.0);
        world.entity_mut(view).insert(continuity);
        let camera = world
            .spawn((
                MainCamera,
                Camera2d,
                Transform::default(),
                Projection::Orthographic(OrthographicProjection::default_2d()),
                PresentsView(view),
            ))
            .id();
        for directed in [false, true] {
            world
                .get_mut::<ResolvedCameraSnapshot>(view)
                .unwrap()
                .0
                .as_mut()
                .unwrap()
                .snapshot
                .director_applied = directed;
            run_camera_stage(&mut world).unwrap();
            let expected = if directed {
                center
            } else {
                center - ae::Vec2::new(40.0, 0.0)
            };
            assert_eq!(
                world
                    .get::<Transform>(camera)
                    .unwrap()
                    .translation
                    .truncate(),
                expected_translation(expected)
            );
        }
    }

    /// Two views in two live rooms (view half, cut V2a): each camera places
    /// its view by the geometry of the view's own room. The rooms differ in
    /// size and the two frames have one centre, so the two cameras differ only
    /// by the room flip.
    #[test]
    fn each_camera_places_its_view_in_the_view_s_own_live_room() {
        use ambition_platformer2d_shared_tangle::lifecycle::{LiveRoomInstance, RoomInstanceRoot};
        let mut world = World::new();
        ambition_platformer2d_shared_tangle::lifecycle::insert_live_room_component(&mut world, room());
        let small = LiveRoomInstance::ACTIVATION.next();
        world.spawn((
            RoomInstanceRoot,
            small,
            ae::RoomGeometry(ae::World::new(
                "small",
                ae::Vec2::new(400.0, 300.0),
                ae::Vec2::new(50.0, 50.0),
                Vec::new(),
            )),
        ));
        world.init_resource::<CameraShakeState>();
        world.init_resource::<ambition_camera_presentation::FinishZoomState>();
        world.init_resource::<ambition_platformer2d_shared_tangle::camera_ease::FinishZoomTuning>();
        let center = ae::Vec2::new(100.0, 200.0);
        let views = [
            spawn_view_in(&mut world, 0, center, 1.0, LiveRoomInstance::ACTIVATION),
            spawn_view_in(&mut world, 1, center, 1.0, small),
        ];
        let cameras = views.map(|view| {
            world
                .spawn((
                    MainCamera,
                    Camera2d,
                    Transform::default(),
                    Projection::Orthographic(OrthographicProjection::default_2d()),
                    PresentsView(view),
                ))
                .id()
        });
        run_camera_stage(&mut world)
            .expect("the camera stage runs while two rooms are live");
        let placed = cameras.map(|camera| world.entity(camera).get::<Transform>().expect("camera transform").translation.truncate());
        assert_eq!(
            placed,
            [expected_translation(center), Vec2::new(100.0 - 200.0, 150.0 - 200.0)],
            "a camera did not place its view by the geometry of the view's own room"
        );
    }

    /// Views own their camera choice (RV1): the view's frame is published
    /// once, whatever renders it, and the 2D adapter writes only the 2D
    /// camera. A `Camera3d` gameplay camera on the same view keeps the
    /// transform and projection it was given; its own adapter places it.
    #[test]
    fn the_2d_adapter_writes_only_the_2d_camera_of_a_view() {
        let mut world = World::new();
        ambition_platformer2d_shared_tangle::lifecycle::insert_live_room_component(&mut world, room());
        world.init_resource::<CameraShakeState>();
        world.init_resource::<ambition_camera_presentation::FinishZoomState>();
        world.init_resource::<ambition_platformer2d_shared_tangle::camera_ease::FinishZoomTuning>();
        let center = ae::Vec2::new(300.0, 200.0);
        let view = spawn_view(&mut world, 0, center, 2.0);
        let flat = world
            .spawn((MainCamera, Camera2d, PresentsView(view)))
            .id();
        let held = Transform::from_xyz(5.0, 6.0, 7.0);
        let deep = world
            .spawn((
                MainCamera,
                Camera3d::default(),
                held,
                Projection::Perspective(PerspectiveProjection::default()),
                PresentsView(view),
            ))
            .id();
        run_camera_stage(&mut world).expect("the camera stage runs");

        let frames = world.resource::<PresentedViewFrames>();
        assert_eq!(frames.0.len(), 1, "two cameras on one view present one frame");
        let frame = *frames.of(view).expect("the presented view has a frame");
        assert_eq!(frame.plane_center, expected_translation(center));
        assert_eq!(frame.orthographic_scale, 2.0);
        assert_eq!(
            world.get::<Transform>(flat).unwrap().translation.truncate(),
            frame.plane_center,
            "the 2D camera is placed at its view's frame"
        );
        assert_eq!(
            *world.get::<Transform>(deep).unwrap(),
            held,
            "the 2D adapter wrote a camera of another renderer"
        );
        assert!(matches!(
            world.get::<Projection>(deep).unwrap(),
            Projection::Perspective(_)
        ));
    }
}
