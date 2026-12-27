//! The camera snapshot's tests, one module for each question.

use super::*;

mod m2_forward_scroll_tests {
    use super::*;
    use ambition_camera_presentation::CameraEaseState;

    fn world() -> ae::World {
        ae::World::new(
            "m2",
            ae::Vec2::new(4000.0, 600.0),
            ae::Vec2::ZERO,
            Vec::new(),
        )
    }

    fn zone(policy: CameraScrollPolicy) -> CameraZoneSpec {
        CameraZoneSpec {
            composition: Default::default(),
            id: "scroll".into(),
            name: "scroll".into(),
            aabb: ae::Aabb::new(ae::Vec2::new(2000.0, 300.0), ae::Vec2::new(2000.0, 300.0)),
            priority: 0,
            zoom: Some(1.0),
            target_offset: ae::Vec2::ZERO,
            easing_hz: None,
            cinematic_lock: false,
            clamp_mode: CameraClampMode::None,
            scroll_policy: policy,
        }
    }

    fn resolve(
        world: &ae::World,
        zones: &[CameraZoneSpec],
        x: f32,
        ease: &mut CameraEaseState,
    ) -> f32 {
        let snap = resolve_follow_camera_snapshot(
            CameraSnapshotResolveInput {
                pull: None,
                policy: None, cutscene: None,
                world,
                camera_zones: zones,
                focus: CameraFocus2d {
                    center_world: ae::Vec2::new(x, 300.0),
                    tick_center_world: ae::Vec2::new(x, 300.0),
                    grounded: false,
                    size: ae::Vec2::new(24.0, 40.0),
                    base_size: ae::Vec2::new(24.0, 40.0),
                    facing: 1.0,
                    velocity_world: ae::Vec2::ZERO,
                    look: 0.0,
                    scale: 1.0,
                },
                base_view: ae::Vec2::new(480.0, 270.0),
                viewport_px: ae::Vec2::new(480.0, 270.0),
                aspect_policy: CameraAspectPolicy::FixedHeight,
                framing: CameraFramingPreset::default(),
                overview_scale: 1.0,
                room_zoom_scale: 1.0,
                overview_camera: false,
                snap_camera: true,
                blink: None,
                dt: 1.0 / 60.0,
                mode: CameraSnapshotResolveMode::Eased,
                extra_clamp_center_world: None,
                chart_transit: None,
                must_frame_world: None,
                view_box: None,
                ease_tuning: CameraEaseTuning::default(),
                screen_framing: None,
                reference_frame: Default::default(),
                subject_down: None,
            },
            Some(ease),
        );
        snap.center_world.x
    }

    /// The wiring, not just the clamp. A player who runs right and then walks
    /// back left leaves the camera where it was. This is the whole of Mary-O's
    /// scroll rule, resolved through the real snapshot path.
    #[test]
    fn a_forward_only_zone_refuses_to_scroll_back() {
        let w = world();
        let zones = [zone(CameraScrollPolicy::ForwardOnlyX)];
        let mut ease = CameraEaseState::default();

        let far = resolve(&w, &zones, 1800.0, &mut ease);
        let back = resolve(&w, &zones, 1400.0, &mut ease);
        assert!(
            (back - far).abs() < 0.5,
            "camera followed the player back: {far} -> {back}"
        );
        // ...and forward progress still works.
        let further = resolve(&w, &zones, 2200.0, &mut ease);
        assert!(further > far + 100.0, "{far} -> {further}");
    }

    /// A `Free` zone — every zone authored before — follows the player both ways, and clears
    /// any watermark it inherited from a forward-only zone it just left.
    #[test]
    fn a_free_zone_follows_both_ways_and_clears_the_watermark() {
        let w = world();
        let zones = [zone(CameraScrollPolicy::Free)];
        let mut ease = CameraEaseState {
            scroll_watermark_x: Some(9999.0),
            ..Default::default()
        };

        let far = resolve(&w, &zones, 1800.0, &mut ease);
        assert!(ease.scroll_watermark_x.is_none(), "leaving clears it");
        let back = resolve(&w, &zones, 1400.0, &mut ease);
        assert!(
            back < far - 100.0,
            "a free camera comes back: {far} -> {back}"
        );
    }
}

mod follow_ease_tests {
    use super::*;

    #[test]
    fn steady_follow_has_the_same_speed_on_short_and_long_frames() {
        let room = ae::World::new(
            "steady_follow",
            ae::Vec2::new(8000.0, 1600.0),
            ae::Vec2::ZERO,
            Vec::new(),
        );
        let mut state = CameraEaseState::default();
        let speed = 400.0;
        let mut x = 2000.0;
        let mut previous_center = x;
        let mut max_error: f32 = 0.0;
        for frame in 0..180 {
            let dt = if frame % 2 == 0 { 1.0 / 120.0 } else { 1.0 / 40.0 };
            x += speed * dt;
            let position = ae::Vec2::new(x, 800.0);
            let body = ae::Vec2::new(24.0, 40.0);
            let view = ae::Vec2::new(640.0, 360.0);
            let camera = resolve_follow_camera_snapshot(
                CameraSnapshotResolveInput {
                    pull: None,
                    policy: None,
                    cutscene: None,
                    world: &room,
                    camera_zones: &[],
                    focus: CameraFocus2d {
                        center_world: position,
                        tick_center_world: position,
                        grounded: true,
                        size: body,
                        base_size: body,
                        facing: 1.0,
                        velocity_world: ae::Vec2::new(speed, 0.0),
                        look: 0.0,
                        scale: 1.0,
                    },
                    base_view: view,
                    viewport_px: view,
                    aspect_policy: CameraAspectPolicy::FixedHeight,
                    framing: CameraFramingPreset::default(),
                    overview_scale: 1.0,
                    room_zoom_scale: 1.0,
                    overview_camera: false,
                    snap_camera: false,
                    blink: None,
                    dt,
                    mode: CameraSnapshotResolveMode::Eased,
                    extra_clamp_center_world: None,
                    ease_tuning: CameraEaseTuning::default(),
                    screen_framing: None,
                    reference_frame: CameraReferenceFrame::default(),
                    subject_down: None,
                    chart_transit: None,
                    must_frame_world: None,
                    view_box: None,
                },
                Some(&mut state),
            );
            if frame >= 90 {
                let pan_speed = (camera.center_world.x - previous_center) / dt;
                max_error = max_error.max((pan_speed - speed).abs());
            }
            previous_center = camera.center_world.x;
        }
        assert!(max_error < 0.5, "the pan speed varied by {max_error} units per second");
    }
}

/// A room as high as two views, with a zone on its lower rows: the corridor
/// of Mary-O 1-2 under its top road.
mod zone_change_tests {
    use super::*;
    use ambition_camera_presentation::CameraEaseState;

    const ZONE_TOP: f32 = 256.0;
    const BODY: ae::Vec2 = ae::Vec2::new(24.0, 40.0);
    /// A sample well inside the lower corridor.
    const DEEP: f32 = 200.0;

    fn world() -> ae::World {
        ae::World::new("rows", ae::Vec2::new(4000.0, 672.0), ae::Vec2::ZERO, Vec::new())
    }

    fn corridor() -> CameraZoneSpec {
        CameraZoneSpec {
            composition: Default::default(),
            id: "corridor".into(),
            name: "corridor".into(),
            aabb: ae::Aabb::new(ae::Vec2::new(2000.0, 464.0), ae::Vec2::new(2000.0, 208.0)),
            priority: 0,
            zoom: Some(1.0),
            target_offset: ae::Vec2::ZERO,
            easing_hz: None,
            cinematic_lock: false,
            clamp_mode: CameraClampMode::ZoneBounds,
            scroll_policy: CameraScrollPolicy::Free,
        }
    }

    /// `feet` is the bottom of the body on the tick; `drawn_ahead` is how far
    /// down the frame clock has carried the drawn body from it.
    fn resolve(
        zones: &[CameraZoneSpec],
        feet: f32,
        drawn_ahead: f32,
        ease: &mut CameraEaseState,
    ) -> CameraSnapshot2d {
        let tick = ae::Vec2::new(2000.0, feet - BODY.y * 0.5);
        resolve_follow_camera_snapshot(
            CameraSnapshotResolveInput {
                pull: None,
                policy: None,
                cutscene: None,
                world: &world(),
                camera_zones: zones,
                focus: CameraFocus2d {
                    center_world: tick + ae::Vec2::new(0.0, drawn_ahead),
                    tick_center_world: tick,
                    grounded: false,
                    size: BODY,
                    base_size: BODY,
                    facing: 1.0,
                    velocity_world: ae::Vec2::ZERO,
                    look: 0.0,
                    scale: 1.0,
                },
                base_view: ae::Vec2::new(480.0, 270.0),
                viewport_px: ae::Vec2::new(480.0, 270.0),
                aspect_policy: CameraAspectPolicy::FixedHeight,
                framing: CameraFramingPreset::default(),
                overview_scale: 1.0,
                room_zoom_scale: 1.0,
                overview_camera: false,
                snap_camera: false,
                blink: None,
                dt: 1.0 / 60.0,
                mode: CameraSnapshotResolveMode::Eased,
                extra_clamp_center_world: None,
                chart_transit: None,
                must_frame_world: None,
                view_box: None,
                ease_tuning: CameraEaseTuning::default(),
                screen_framing: None,
                reference_frame: Default::default(),
                subject_down: None,
            },
            Some(ease),
        )
    }

    #[test]
    fn fitting_uses_viewing_bounds_instead_of_the_activation_gate() {
        use ambition_platformer2d_world::rooms::CameraFit;
        let mut gate = corridor();
        gate.aabb = ae::Aabb::new(ae::Vec2::new(2000.0,380.0),ae::Vec2::new(10.0,10.0));
        gate.composition.fit = CameraFit::FitView;
        gate.clamp_mode = CameraClampMode::RoomBounds;
        let frame = resolve(&[gate.clone()],400.0,0.0,&mut CameraEaseState::default());
        assert_eq!(frame.zoom_multiplier,1.0);
        gate.clamp_mode = CameraClampMode::ZoneBounds;
        gate.composition.bounds = Some(ae::Aabb::new(ae::Vec2::new(2000.0,336.0),ae::Vec2::new(2000.0,336.0)));
        let frame = resolve(&[gate],400.0,0.0,&mut CameraEaseState::default());
        assert_eq!(frame.zoom_multiplier,1.0);
    }

    #[test]
    fn a_fixed_roof_composition_holds_a_jump_and_releases_on_drop() {
        let mut upper = corridor();
        upper.id = "upper".into();
        upper.aabb = ae::Aabb::new(ae::Vec2::new(2000.0,128.0),ae::Vec2::new(2000.0,128.0));
        upper.priority = 10;
        upper.composition.sample = ambition_platformer2d_world::rooms::CameraActivationSample::Feet;
        upper.composition.target_y = Some(240.0);
        upper.clamp_mode = CameraClampMode::RoomBounds;
        let zones = [corridor(),upper];
        let mut ease = CameraEaseState::default();
        let resolve = |y: f32, grounded: bool, snap: bool, state: &mut CameraEaseState| {
            let at = ae::Vec2::new(2000.0, y);
            resolve_follow_camera_snapshot(
                CameraSnapshotResolveInput {
                    pull: None,
                    policy: None,
                    cutscene: None,
                    world: &world(),
                    camera_zones: &zones,
                    focus: CameraFocus2d {
                        center_world: at
                            + ae::Vec2::new(
                                0.0,
                                if !grounded && y < ZONE_TOP - BODY.y * 0.5 {
                                    -3.0
                                } else {
                                    0.0
                                },
                            ),
                        tick_center_world: at,
                        grounded,
                        size: BODY,
                        base_size: BODY,
                        facing: 1.0,
                        velocity_world: ae::Vec2::ZERO,
                        look: 0.0,
                        scale: 1.0,
                    },
                    base_view: ae::Vec2::new(568.0, 320.0),
                    viewport_px: ae::Vec2::new(1200.0, 900.0),
                    aspect_policy: CameraAspectPolicy::FitDesign,
                    framing: CameraFramingPreset::default(),
                    overview_scale: 1.0,
                    room_zoom_scale: 1.0,
                    overview_camera: false,
                    snap_camera: snap,
                    blink: None,
                    dt: 1.0 / 120.0,
                    mode: CameraSnapshotResolveMode::Eased,
                    extra_clamp_center_world: None,
                    chart_transit: None,
                    must_frame_world: None,
                    view_box: None,
                    ease_tuning: CameraEaseTuning {
                        ..Default::default()
                    },
                    screen_framing: None,
                    reference_frame: Default::default(),
                    subject_down: None,
                },
                Some(state),
            )
        };
        let roof = ZONE_TOP - BODY.y * 0.5;
        let standing = resolve(roof, true, true, &mut ease).center_world.y;
        for y in (0..115)
            .chain((0..115).rev())
            .map(|rise| roof - rise as f32)
        {
            let jump = resolve(y, false, false, &mut ease);
            assert!((jump.center_world.y - standing).abs() < 0.001);
        }
        assert!((resolve(roof, true, false, &mut ease).center_world.y - standing).abs() < 0.001);
        for y in 0..240 {
            resolve(roof + y as f32, false, false, &mut ease);
        }
        assert!(resolve(roof + 240.0, true, false, &mut ease).center_world.y > standing + 100.0);
        let airborne = resolve(roof - 64.0, false, false, &mut ease);
        assert_eq!(airborne.active_camera_zone.as_deref(),Some("upper"));
        assert_eq!(airborne.target_world.y,240.0);
        let landed = resolve(roof, true, false, &mut ease);
        assert_eq!(landed.target_world.y,airborne.target_world.y);
    }

    /// She comes down on the top line of the zone. The drawn body is under the
    /// line for a frame; the body is not, and the camera stays where it is.
    #[test]
    fn a_body_drawn_ahead_of_its_tick_is_not_in_a_zone_it_has_not_reached() {
        let zones = [corridor()];
        let mut ease = CameraEaseState::default();
        let mut still = resolve(&zones, ZONE_TOP, 0.0, &mut ease);
        for _ in 0..120 {
            still = resolve(&zones, ZONE_TOP, 0.0, &mut ease);
        }
        assert_eq!(still.active_camera_zone, None, "feet on the line are not in the zone");

        let landing = resolve(&zones, ZONE_TOP, 6.0, &mut ease);
        assert_eq!(
            landing.active_camera_zone, None,
            "the drawn body put her in the zone, and the body on the tick is not in it"
        );
        assert!(
            (landing.center_world.y - still.center_world.y).abs() < 8.0,
            "the camera went {} units in the frame she landed",
            landing.center_world.y - still.center_world.y
        );
    }

    /// She goes down through the line and into the zone, at a walk. The zone
    /// takes the frame over across its band, and the centre goes to the zone's
    /// clamp with her and never steps.
    #[test]
    fn the_centre_does_not_step_when_the_zone_changes() {
        let zones = [corridor()];
        let mut ease = CameraEaseState::default();
        let mut last = resolve(&zones, ZONE_TOP, 0.0, &mut ease);
        for _ in 0..120 {
            last = resolve(&zones, ZONE_TOP, 0.0, &mut ease);
        }
        let above = last.center_world.y;

        let mut largest = 0.0f32;
        for k in 0..240 {
            // Down 2 units a tick until her centre is past the band.
            let feet = ZONE_TOP + (2.0 * k as f32).min(DEEP);
            let next = resolve(&zones, feet, 0.0, &mut ease);
            largest = largest.max((next.center_world.y - last.center_world.y).abs());
            last = next;
        }
        assert_eq!(last.active_camera_zone.as_deref(), Some("corridor"));
        let travelled = last.center_world.y - above;
        assert!(travelled > 100.0, "the zone did not move the camera: {travelled}");
        assert!(
            largest < travelled * 0.2,
            "the camera went {largest} of {travelled} units in one tick"
        );
        // The centre ends where the zone frames her alone (a camera that
        // starts there, with no history).
        let alone = resolve(&zones, ZONE_TOP + DEEP, 0.0, &mut CameraEaseState::default());
        assert!(
            (last.center_world.y - alone.center_world.y).abs() < 0.5,
            "{} against {}",
            last.center_world.y,
            alone.center_world.y
        );
    }

}

mod cast_framing_tests {
    use super::*;

    fn frame(x: f32, w: f32) -> CastFrame {
        CastFrame { centre: ae::Vec2::new(x, 0.0), size: ae::Vec2::new(w, w * 0.5625) }
    }

    fn ease(pan: f32, zoom_out: f32, zoom_in: f32, max_step: f32) -> CastEase {
        CastEase { pan, zoom_out, zoom_in, max_step }
    }

    /// A match may ease the zoom OUT too (Smash: a launch leads the view out
    /// at its own rate); the engine's `None` (a share of 1) adopts it at once.
    #[test]
    fn the_view_opens_at_the_zoom_out_rate_and_at_once_without_one() {
        let alpha = 1.0 - (-4.0_f32 / 60.0).exp();
        let eased = ease_cast_frame(frame(0.0, 100.0), frame(0.0, 200.0), ease(0.5, alpha, 0.5, f32::INFINITY));
        assert!(eased.size.x > 100.0 && eased.size.x < 110.0, "a 4 Hz open moves ~6% of the gap: {:?}", eased.size);
        let adopted = ease_cast_frame(frame(0.0, 100.0), frame(0.0, 200.0), ease(0.5, 1.0, 0.5, f32::INFINITY));
        assert_eq!(adopted.size.x, 200.0, "no zoom-out rate adopts");
    }

    /// The centre and the size follow on their own rates: a fight that moves
    /// pans without zooming, a fight that spreads zooms without panning.
    #[test]
    fn pan_and_zoom_follow_separately() {
        let moved = ease_cast_frame(frame(0.0, 300.0), frame(100.0, 300.0), ease(0.25, 0.1, 0.1, f32::INFINITY));
        assert_eq!(moved.centre.x, 25.0, "the pan share of the gap");
        assert_eq!(moved.size.x, 300.0, "a move does not zoom");
        let spread = ease_cast_frame(frame(0.0, 300.0), frame(0.0, 400.0), ease(0.25, 0.1, 0.1, f32::INFINITY));
        assert_eq!(spread.centre.x, 0.0, "a spread does not pan");
        assert!((spread.size.x - 310.0).abs() < 1e-3);
    }

    /// The camera box: a body past the match's bounds is framed AT the bound.
    #[test]
    fn the_cast_stops_at_the_camera_box() {
        let world = ae::World::new("stage", ae::Vec2::new(640.0, 480.0), ae::Vec2::ZERO, Vec::new());
        let bounds = ambition_platformer2d_shared_tangle::markers::CastCameraBounds { side: 280.0, rise: 170.0, fall: 100.0 };
        let view_box = cast_camera_box(&world, bounds);
        assert_eq!(ae::Vec2::from(view_box.min), ae::Vec2::new(-280.0, -170.0));
        assert_eq!(ae::Vec2::from(view_box.max), ae::Vec2::new(920.0, 580.0));

        // One body on stage, one launched 350 px past the right side.
        let cast = ae::Aabb { min: ae::Vec2::new(300.0, 250.0).into(), max: ae::Vec2::new(990.0, 300.0).into() };
        let clipped = clip_cast_to_box(cast, view_box);
        assert_eq!(ae::Vec2::from(clipped.max).x, 920.0, "the launched body is framed at the bound");
        assert_eq!(ae::Vec2::from(clipped.min), ae::Vec2::new(300.0, 250.0), "the body on stage is untouched");
    }

    /// A fighter leaving play collapses the cast box, and the frame it happens
    /// on must look like every other frame.
    ///
    /// Exponential easing alone cannot promise that: it moves a FRACTION of the
    /// gap, so the step it takes scales with the size of the discontinuity —
    /// the bigger the cut, the bigger the jerk. This is the regression that
    /// produced a visible camera cut on the frame a stock was taken.
    #[test]
    fn a_collapse_of_any_size_closes_at_the_same_speed() {
        let dt = 1.0 / 60.0;
        let alpha = (1.0 - (-10.0_f32 * dt).exp()).clamp(0.0, 1.0);
        let max_step = CAST_FRAMING_CLOSE_MAX_UNITS_PER_S * dt;
        let close = |to: f32| {
            let eased = ease_cast_frame(frame(0.0, 600.0), frame(0.0, to), ease(alpha, 1.0, alpha, max_step));
            (eased.size.x - 600.0) * 0.5
        };

        // An edge collapsing inward by a little, and by a lot.
        let small = close(560.0);
        let huge = close(-400.0);
        assert!(small < 0.0 && huge < 0.0, "both close inward");
        assert!(
            huge.abs() <= max_step + 1e-3,
            "a 500-unit collapse must not move {max_step} in one frame: moved {huge}"
        );
        // THE PROPERTY, stated as size-independence: once past the cap, how far
        // the framing moves this frame stops depending on how big the
        // discontinuity was. Uncapped, a 500-unit collapse steps 40 and a
        // 50,000-unit one steps 4,000 — the jerk scaling with the cut is the
        // whole defect.
        let enormous = close(-50_000.0);
        assert_eq!(
            huge, enormous,
            "a collapse 100x larger must move the framing exactly as far"
        );
        assert!(
            small.abs() < max_step,
            "a small collapse still eases rather than riding the cap: {small}"
        );
    }

    /// THE OTHER HALF of what the cap owes, and the one it originally broke.
    ///
    /// Size-independence says a big collapse and a small one move the framing
    /// equally. It says nothing about whether the framing KEEPS UP with a
    /// fight, and the first cap traded one property for the other: a general
    /// speed limit cannot tell a collapse from an APPROACH, so at 240 units/s
    /// it throttled ordinary play and the view lagged the fight forever.
    ///
    /// The cap is armed by a population DROP now, so during ordinary play the
    /// allowance is unbounded and the exponential rate alone governs. This is
    /// that rule, and it is the one that failed on the gate.
    #[test]
    fn ordinary_play_is_never_governed_by_the_cap() {
        let dt = 1.0 / 60.0;
        assert_eq!(
            cast_close_allowance(0.0, dt),
            f32::INFINITY,
            "an approach must be tracked by the rate alone"
        );
        assert!(
            cast_close_allowance(CAST_FRAMING_SETTLE_SECONDS, dt).is_finite(),
            "a settling collapse must be capped"
        );

        // And ONE of the two arming rules — the population half.
        assert!(a_cast_member_was_lost(Some(4), 3), "an elimination arms it");
        assert!(
            !a_cast_member_was_lost(Some(3), 3),
            "a steady cast does not"
        );
        assert!(
            !a_cast_member_was_lost(Some(3), 4),
            "a respawn grows the box OUTWARD, which is adopted immediately"
        );
        assert!(
            !a_cast_member_was_lost(None, 2),
            "the first frame adopts rather than settling"
        );
    }

    /// A FIGHTER THAT LOSES A STOCK NEVER LEAVES THE CAST, and that is why the
    /// population test alone could not see it.
    ///
    /// Measured before this existed: over one 5,400-tick CPU match the three
    /// largest single-tick camera steps were the three stock losses — 143.7,
    /// 86.3 and 82.1 world units against a p99 of 13.1 for every other tick in
    /// the match. The elimination, which DOES drop the population, was already
    /// smooth at 3.3. The cap was doing its job perfectly for the case it knew
    /// about and was blind to its sibling.
    ///
    /// The negative cases are the whole test: a body travelling fast under its
    /// own power must NOT arm the cap, or this becomes the general speed limit
    /// that was already tried and reverted for lagging every approach.
    #[test]
    fn a_respawned_fighter_is_a_discontinuity_even_though_the_cast_is_the_same_size() {
        use bevy::prelude::Entity;
        let body = Entity::from_raw_u32(1).unwrap();
        let other = Entity::from_raw_u32(2).unwrap();

        // First sight of a member cannot be a teleport.
        let mut seen = Vec::new();
        assert!(placed_cast_members(
            &mut seen,
            &[(body, ae::Vec2::new(100.0, 0.0), ae::Vec2::ZERO)]
        )
        .is_empty());

        // Ordinary travel, at a speed a launch really reaches.
        assert!(placed_cast_members(
            &mut seen,
            &[(body, ae::Vec2::new(125.0, 0.0), ae::Vec2::new(1500.0, 0.0))]
        )
        .is_empty());

        // THE RESPAWN: `reset_body_clusters` zeroes velocity and puts the body
        // over the platform, so the step is enormous and nothing was moving.
        assert_eq!(
            placed_cast_members(
                &mut seen,
                &[(body, ae::Vec2::new(900.0, -400.0), ae::Vec2::ZERO)]
            ),
            vec![body],
            "and it names WHICH body, so the caller can sit it out of the box"
        );

        // A second member joining is not a teleport — it has no history, and a
        // cast that GREW is the case the population rule already handles by
        // adopting the outward edge immediately.
        assert!(placed_cast_members(
            &mut seen,
            &[
                (body, ae::Vec2::new(900.0, -400.0), ae::Vec2::ZERO),
                (other, ae::Vec2::new(-900.0, -400.0), ae::Vec2::ZERO),
            ]
        )
        .is_empty());
    }

    /// The cap has to be small enough that a collapse lands as ordinary motion.
    ///
    /// It used to owe a second, contradictory thing — clearing the speed a body
    /// travels — because an ungated cap governed ordinary play too. Gating it on
    /// a population drop removed that constraint, which is what made a value
    /// this low possible: what it now trades is settle TIME against how much of
    /// the collapse lands on one frame, and nothing else.
    #[test]
    fn a_collapse_lands_as_ordinary_motion() {
        let dt = 1.0 / 60.0;
        // The elimination that started this: 241 units of collapse.
        const OBSERVED_COLLAPSE: f32 = 241.4;
        // The largest step the camera takes on an ordinary frame of a real
        // match, measured by `the_framing_centre_absorbs_an_elimination…`.
        const ORDINARY_CENTRE_STEP: f32 = 20.0;

        let edge_step = CAST_FRAMING_CLOSE_MAX_UNITS_PER_S * dt;
        // One edge collapsing moves the box CENTRE by half as much.
        let centre_step = edge_step / 2.0;
        assert!(
            centre_step < ORDINARY_CENTRE_STEP / 2.0,
            "a collapse contributes {centre_step} to the centre, which is not \
             comfortably inside an ordinary frame's {ORDINARY_CENTRE_STEP}"
        );

        // And it still settles promptly rather than crawling for seconds.
        let settle_seconds = OBSERVED_COLLAPSE / CAST_FRAMING_CLOSE_MAX_UNITS_PER_S;
        assert!(
            settle_seconds < CAST_FRAMING_SETTLE_SECONDS * 1.5,
            "a {OBSERVED_COLLAPSE}-unit collapse takes {settle_seconds}s, longer \
             than the window that arms the cap"
        );
    }

    /// With no zoom-out rate the view opens at once, however far: a body
    /// leaving across the whole room is never left behind by the frame.
    #[test]
    fn an_unrated_view_opens_at_once() {
        let max_step = CAST_FRAMING_CLOSE_MAX_UNITS_PER_S / 60.0;
        let opened = ease_cast_frame(frame(0.0, 200.0), frame(0.0, 5_000.0), ease(0.5, 1.0, 0.5, max_step));
        assert_eq!(opened.size.x, 5_000.0);
    }

    /// The close never overshoots the size it is chasing, however small the gap.
    #[test]
    fn closing_settles_exactly_on_the_target() {
        let alpha = (1.0 - (-10.0_f32 / 60.0).exp()).clamp(0.0, 1.0);
        let max_step = CAST_FRAMING_CLOSE_MAX_UNITS_PER_S / 60.0;
        let settled = ease_cast_frame(frame(0.0, 200.0), frame(0.0, 199.8), ease(alpha, 1.0, alpha, max_step));
        assert!((199.8..=200.0).contains(&settled.size.x), "closing overshot its target: {:?}", settled.size);
    }
}

mod soft_framing_tests {
    use super::*;
    use ambition_camera_presentation::CameraEaseState;

    /// ⛔⛔ ONE PLACE DECIDES THE DEFAULT FRAMING.
    ///
    /// `CameraSnapshot2d::default()` used to hardcode `800x450` — correct while
    /// `Combat` was the shipped default, and silently wrong the moment the
    /// default moved to `Duel` (568x320) for Smash-like readability. Nothing
    /// reads a default snapshot in production today, so the disagreement would
    /// have waited here until something did.
    ///
    /// ⇒ This test fails if the two ever diverge again, which is the only thing
    /// that makes "derived" true rather than merely currently-equal.
    #[test]
    fn the_default_snapshot_frames_itself_from_the_shipped_preset() {
        let (w, h) = ambition_persistence::settings::video::CameraZoomPreset::default().base_view();
        let snapshot = CameraSnapshot2d::default();

        assert_eq!(snapshot.base_view, ae::Vec2::new(w, h));
        assert_eq!(snapshot.requested_view, ae::Vec2::new(w, h));
        assert_eq!(snapshot.visible_view, ae::Vec2::new(w, h));
    }

    const VIEW: ae::Vec2 = ae::Vec2::new(800.0, 450.0);
    const BODY: ae::Vec2 = ae::Vec2::new(24.0, 40.0);

    fn world() -> ae::World {
        ae::World::new(
            "framing",
            ae::Vec2::new(40_000.0, 40_000.0),
            ae::Vec2::ZERO,
            Vec::new(),
        )
    }

    /// A generous centered region with no padding and no look-ahead, so the
    /// admissible interval is easy to state by hand.
    fn framing(region: NormalizedScreenRegion) -> CameraScreenFraming {
        CameraScreenFraming {
            active: true,
            subject_safe_region: region,
            subject_padding_px: ae::Vec2::ZERO,
            look_ahead_seconds: 0.0,
        }
    }

    fn zone(cinematic_lock: bool) -> CameraZoneSpec {
        CameraZoneSpec {
            composition: Default::default(),
            id: "lock".into(),
            name: "lock".into(),
            aabb: ae::Aabb::new(ae::Vec2::splat(20_000.0), ae::Vec2::splat(10_000.0)),
            priority: 0,
            zoom: Some(1.0),
            target_offset: ae::Vec2::ZERO,
            easing_hz: None,
            cinematic_lock,
            clamp_mode: CameraClampMode::None,
            scroll_policy: CameraScrollPolicy::Free,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn resolve(
        world: &ae::World,
        zones: &[CameraZoneSpec],
        pos: ae::Vec2,
        vel: ae::Vec2,
        screen_framing: Option<CameraScreenFraming>,
        ease: &mut CameraEaseState,
    ) -> CameraSnapshot2d {
        resolve_follow_camera_snapshot(
            CameraSnapshotResolveInput {
                pull: None,
                policy: None, cutscene: None,
                world,
                camera_zones: zones,
                focus: CameraFocus2d {
                    center_world: pos,
                    tick_center_world: pos,
                    grounded: false,
                    size: BODY,
                    base_size: BODY,
                    facing: if vel.x < 0.0 { -1.0 } else { 1.0 },
                    velocity_world: vel,
                    look: 0.0,
                    scale: 1.0,
                },
                base_view: VIEW,
                viewport_px: VIEW,
                aspect_policy: CameraAspectPolicy::FixedHeight,
                framing: CameraFramingPreset::default(),
                overview_scale: 1.0,
                room_zoom_scale: 1.0,
                overview_camera: false,
                snap_camera: false,
                blink: None,
                dt: 1.0 / 60.0,
                mode: CameraSnapshotResolveMode::Eased,
                extra_clamp_center_world: None,
                chart_transit: None,
                must_frame_world: None,
                view_box: None,
                ease_tuning: CameraEaseTuning::default(),
                screen_framing,
                reference_frame: Default::default(),
                subject_down: None,
            },
            Some(ease),
        )
    }

    /// Seed the ease state so `target_initialized` is true and the camera has a
    /// definite "where it is now" for the deadzone to hold.
    fn seeded(at: ae::Vec2) -> CameraEaseState {
        CameraEaseState {
            target_initialized: true,
            live_target_world: at,
            ..Default::default()
        }
    }

    /// The deadzone: while the subject stays inside the region the camera
    /// target does not move at all. This is the whole point — a camera that
    /// still crept toward center would not be "soft", just slow.
    #[test]
    fn the_camera_holds_still_while_the_subject_stays_inside_the_region() {
        let w = world();
        let start = ae::Vec2::new(20_000.0, 20_000.0);
        let mut ease = seeded(start);
        let region = NormalizedScreenRegion::centered_inset(0.25, 0.25);

        // Half the region is 200px wide in world units here, so ±100 is well
        // inside it.
        for dx in [0.0, 40.0, -60.0, 90.0] {
            let snap = resolve(
                &w,
                &[],
                start + ae::Vec2::new(dx, 0.0),
                ae::Vec2::ZERO,
                Some(framing(region)),
                &mut ease,
            );
            assert!(
                (snap.target_world - start).length() < 0.001,
                "camera drifted to {:?} for dx={dx}",
                snap.target_world,
            );
        }
    }

    /// Crossing an edge moves the camera by exactly the correction needed to
    /// put the protected bounds back on that edge — no more.
    #[test]
    fn crossing_an_edge_applies_only_the_needed_correction() {
        let w = world();
        let start = ae::Vec2::new(20_000.0, 20_000.0);
        let region = NormalizedScreenRegion::centered_inset(0.25, 0.25);
        let mut ease = seeded(start);

        // Region right edge sits at 0.75 of an 800-wide view => 200 world units
        // right of centre. The body half-width is 12, so the camera must start
        // moving once the subject centre passes +188.
        let overshoot = 60.0;
        let subject = start + ae::Vec2::new(200.0 - BODY.x * 0.5 + overshoot, 0.0);

        // The deadzone sets the TARGET; the existing 8 Hz ease carries the
        // camera there, so settle before measuring the correction.
        let mut snap = resolve(
            &w,
            &[],
            subject,
            ae::Vec2::ZERO,
            Some(framing(region)),
            &mut ease,
        );
        for _ in 0..400 {
            snap = resolve(
                &w,
                &[],
                subject,
                ae::Vec2::ZERO,
                Some(framing(region)),
                &mut ease,
            );
        }

        assert!(
            (snap.target_world.x - (start.x + overshoot)).abs() < 0.5,
            "expected a {overshoot} correction, camera settled at {:?}",
            snap.target_world,
        );
        assert!(
            (snap.target_world.y - start.y).abs() < 0.5,
            "an x-axis crossing must not move y",
        );
    }

    /// Look-ahead extends the protected bounds along the velocity, so a fast
    /// runner pushes the camera earlier than a stationary one at the same spot.
    #[test]
    fn look_ahead_pushes_the_camera_earlier_when_moving_fast() {
        let w = world();
        let start = ae::Vec2::new(20_000.0, 20_000.0);
        let region = NormalizedScreenRegion::centered_inset(0.25, 0.25);
        let subject = start + ae::Vec2::new(100.0, 0.0);

        let settle = |velocity, screen_framing, ease: &mut CameraEaseState| {
            let mut snap = resolve(&w, &[], subject, velocity, Some(screen_framing), ease);
            for _ in 0..400 {
                snap = resolve(&w, &[], subject, velocity, Some(screen_framing), ease);
            }
            snap
        };

        let mut still_ease = seeded(start);
        let still = settle(ae::Vec2::ZERO, framing(region), &mut still_ease);

        let mut fast_ease = seeded(start);
        let fast = settle(
            ae::Vec2::new(1200.0, 0.0),
            CameraScreenFraming {
                look_ahead_seconds: 0.25,
                ..framing(region)
            },
            &mut fast_ease,
        );

        assert!(
            (still.target_world.x - start.x).abs() < 0.5,
            "a standing subject at +100 is still inside the region",
        );
        assert!(
            fast.target_world.x > still.target_world.x + 50.0,
            "look-ahead should lead the runner: {} vs {}",
            fast.target_world.x,
            still.target_world.x,
        );
    }

    /// A cinematic camera zone has taken authorship of the composition; a
    /// deadzone must not fight it.
    #[test]
    fn a_cinematic_lock_bypasses_soft_framing() {
        let w = world();
        let start = ae::Vec2::new(20_000.0, 20_000.0);
        let region = NormalizedScreenRegion::centered_inset(0.25, 0.25);
        let zones = [zone(true)];
        let mut ease = seeded(start);

        let snap = resolve(
            &w,
            &zones,
            start + ae::Vec2::new(3000.0, 0.0),
            ae::Vec2::ZERO,
            Some(framing(region)),
            &mut ease,
        );
        // The locked zone's centre wins outright.
        assert!(
            (snap.target_world - zones[0].aabb.center()).length() < 1.0,
            "cinematic lock lost to the deadzone: {:?}",
            snap.target_world,
        );
    }

    /// Protected bounds wider than the region on an axis cannot be satisfied;
    /// centering them beats snapping to an arbitrary edge.
    #[test]
    fn bounds_larger_than_the_region_center_instead_of_snapping() {
        let w = world();
        let start = ae::Vec2::new(20_000.0, 20_000.0);
        let subject = start + ae::Vec2::new(500.0, 0.0);
        // A one-percent-wide region no body can fit inside.
        let region = NormalizedScreenRegion::centered_inset(0.495, 0.495);
        let mut ease = seeded(start);

        let mut snap = resolve(
            &w,
            &[],
            subject,
            ae::Vec2::ZERO,
            Some(framing(region)),
            &mut ease,
        );
        for _ in 0..400 {
            snap = resolve(
                &w,
                &[],
                subject,
                ae::Vec2::ZERO,
                Some(framing(region)),
                &mut ease,
            );
        }
        assert!(
            (snap.target_world.x - subject.x).abs() < 1.0,
            "an unsatisfiable axis should centre on the subject, got {:?}",
            snap.target_world,
        );
    }

    /// Oracle 9's sim-side half: an inactive framing fact resolves BIT-IDENTICALLY
    /// to passing nothing, so a game that declares no profile — and every
    /// headless run and capture — is untouched by this feature existing.
    #[test]
    fn inactive_framing_is_identical_to_no_framing() {
        let w = world();
        let start = ae::Vec2::new(20_000.0, 20_000.0);

        for offset in [0.0, 250.0, -900.0] {
            let subject = start + ae::Vec2::new(offset, 30.0);
            let velocity = ae::Vec2::new(offset, 0.0);

            let mut none_ease = seeded(start);
            let none = resolve(&w, &[], subject, velocity, None, &mut none_ease);

            let mut off_ease = seeded(start);
            let off = resolve(
                &w,
                &[],
                subject,
                velocity,
                Some(CameraScreenFraming::default()),
                &mut off_ease,
            );

            assert_eq!(none, off, "inactive framing changed the snapshot");
            assert_eq!(none_ease.live_target_world, off_ease.live_target_world);
        }
    }
}

mod reference_frame_tests {
    use super::*;

    const HALF_PI: f32 = std::f32::consts::FRAC_PI_2;

    /// A view that never states a policy must present exactly as it did before
    /// the policy existed, whatever its subject is doing.
    #[test]
    fn world_fixed_never_rolls() {
        for down in [
            ae::Vec2::new(0.0, 1.0),
            ae::Vec2::new(1.0, 0.0),
            ae::Vec2::new(0.0, -1.0),
            ae::Vec2::new(-0.7, 0.7),
        ] {
            assert_eq!(
                observer_roll_radians(CameraReferenceFrame::default(), Some(down)),
                0.0,
                "the default policy rolled for a subject down of {down:?}"
            );
        }
    }

    /// A subject-relative view puts the subject's feet at the bottom.
    ///
    /// Ordinary gravity must be the identity or every existing room would tilt the moment the mode
    /// is selected.
    #[test]
    fn subject_frame_orients_on_the_subjects_down_axis() {
        let roll = |x: f32, y: f32| {
            observer_roll_radians(
                CameraReferenceFrame::SubjectFrame,
                Some(ae::Vec2::new(x, y)),
            )
        };
        assert_eq!(roll(0.0, 1.0), 0.0, "ordinary gravity must not tilt a view");
        assert!(
            (roll(0.0, -1.0).abs() - std::f32::consts::PI).abs() < 1e-5,
            "inverted gravity turns the view over, got {}",
            roll(0.0, -1.0)
        );
        assert!(
            (roll(1.0, 0.0) - HALF_PI).abs() < 1e-5,
            "gravity toward +x rolls one quarter turn, got {}",
            roll(1.0, 0.0)
        );
        assert!(
            (roll(-1.0, 0.0) + HALF_PI).abs() < 1e-5,
            "gravity toward -x rolls the OTHER quarter turn, got {}",
            roll(-1.0, 0.0)
        );
        // Not only the cardinals: the frame model permits any orientation, and a
        // policy that quantised to four would be a different feature.
        assert!(
            (roll(1.0, 1.0) - HALF_PI / 2.0).abs() < 1e-5,
            "a diagonal frame rolls by its own angle, got {}",
            roll(1.0, 1.0)
        );
        // Magnitude is irrelevant — this is a direction.
        assert!((roll(0.0, 42.0)).abs() < 1e-6);
        assert!((roll(9.0, 0.0) - HALF_PI).abs() < 1e-5);
    }

    /// No subject is not an error. A view framing a cast, or nothing, reads
    /// as world-fixed rather than as a missing value to unwrap.
    #[test]
    fn a_subject_frame_view_without_a_subject_stays_upright() {
        assert_eq!(
            observer_roll_radians(CameraReferenceFrame::SubjectFrame, None),
            0.0
        );
        assert_eq!(
            observer_roll_radians(CameraReferenceFrame::SubjectFrame, Some(ae::Vec2::ZERO)),
            0.0,
            "a degenerate down axis must not produce a NaN roll"
        );
    }

    ///  this is the behaviour that shipped, and it must be preserved to the
    /// bit: the renderer overwrote `rotation_radians` with the portal roll, and
    /// under `WorldFixed` the composed rule has to agree exactly — the base is
    /// identically zero, so the composition is the identity on the chart roll.
    #[test]
    fn a_world_fixed_view_presents_exactly_the_chart_rotation() {
        for chart in [0.0, HALF_PI, -HALF_PI, std::f32::consts::PI, 0.37] {
            assert_eq!(
                presented_roll_radians(
                    CameraReferenceFrame::WorldFixed,
                    Some(ae::Vec2::new(0.0, 1.0)),
                    Some(CameraChartTransit {
                        chart_roll_radians: chart,
                        observer_roll_at_entry: 0.0,
                    }),
                ),
                chart,
                "a world-fixed view must present the portal's roll unchanged"
            );
        }
        // And gives it back when the crossing ends.
        assert_eq!(
            presented_roll_radians(
                CameraReferenceFrame::WorldFixed,
                Some(ae::Vec2::new(0.0, 1.0)),
                None
            ),
            0.0
        );
    }

    /// A subject-frame view adds the chart rotation when the portal did not
    /// move its frame.
    ///
    /// Body somersaults, gravity is the same on both sides: the base roll never
    /// changes, so the crossing needs the map's rotation on top of it to keep
    /// the image continuous, and returns to base afterwards.
    #[test]
    fn a_crossing_that_leaves_the_frame_alone_adds_its_rotation() {
        let inverted = ae::Vec2::new(0.0, -1.0);
        let base = observer_roll_radians(CameraReferenceFrame::SubjectFrame, Some(inverted));
        let presented = presented_roll_radians(
            CameraReferenceFrame::SubjectFrame,
            Some(inverted),
            Some(CameraChartTransit {
                chart_roll_radians: HALF_PI,
                // The frame did not move, so the roll adopted at entry is still
                // the live base.
                observer_roll_at_entry: base,
            }),
        );
        assert!(
            (presented - (base + HALF_PI)).abs() < 1e-5,
            "expected {} + {HALF_PI}, got {presented}",
            base
        );
    }

    ///  A CROSSING THAT ROTATES THE BODY'S OWN FRAME MUST NOT COUNT TWICE.
    ///
    /// This is the case the naive rule gets wrong, and it is the reason the
    /// composition is not an addition of two independently-derived angles. A
    /// floor→wall portal rotates the map by a quarter turn AND leaves the body
    /// standing on what is now its floor — so a subject-frame view's base roll
    /// has already moved by that same quarter turn the instant the body crossed.
    /// Adding the chart rotation to the LIVE base would spin the world a full
    /// half turn through the seam and then spin it back.
    ///
    /// The rule composes against the roll adopted at ENTRY, so the presented
    /// roll during the crossing is exactly the destination's base roll: the view
    /// arrives where it was always going to arrive, with no overshoot.
    #[test]
    fn a_crossing_that_rotates_the_frame_does_not_double_count() {
        let before = ae::Vec2::new(0.0, 1.0);
        let after = ae::Vec2::new(1.0, 0.0);
        let base_before = observer_roll_radians(CameraReferenceFrame::SubjectFrame, Some(before));
        let base_after = observer_roll_radians(CameraReferenceFrame::SubjectFrame, Some(after));
        // The portal's map rotation IS the frame change here.
        let chart = base_after - base_before;
        let presented = presented_roll_radians(
            CameraReferenceFrame::SubjectFrame,
            // The body has crossed: its live down is already the destination's.
            Some(after),
            Some(CameraChartTransit {
                chart_roll_radians: chart,
                observer_roll_at_entry: base_before,
            }),
        );
        assert!(
            (presented - base_after).abs() < 1e-5,
            "a frame-rotating crossing must present the destination's own roll \
             ({base_after}), not it plus the map again; got {presented}"
        );
        // The poison: the rule this replaces.
        let naive = base_after + chart;
        assert!(
            (naive - presented).abs() > 1e-3,
            "this test proves nothing unless the naive rule actually differs"
        );
    }

    /// An upright view's clamp footprint is its viewport, exactly.
    ///
    /// The rotation-aware clamp must be the identity for every view that is not
    /// rolled, which is every view outside a transit. If this drifts, every room
    /// in the game re-frames.
    #[test]
    fn an_upright_view_clamps_by_its_own_extents() {
        for (w, h) in [(400.0, 225.0), (225.0, 400.0), (1.0, 1.0), (960.0, 540.0)] {
            assert_eq!(rolled_view_half_extents(w, h, 0.0), (w, h));
        }
    }

    /// `portal_transit_roll` returns ±π/2 for a floor↔wall pair, so this is not
    /// a future mode's problem: it is what a portal does today. A 400×225 view
    /// rolled a quarter turn is 225 wide and 400 tall in the world, and clamping
    /// it as 400×225 lets it show past the room's floor and ceiling.
    #[test]
    fn a_quarter_turn_swaps_the_footprint() {
        let (w, h) = (400.0f32, 225.0f32);
        for quarter in [HALF_PI, -HALF_PI] {
            let (rw, rh) = rolled_view_half_extents(w, h, quarter);
            assert!(
                (rw - h).abs() < 1e-3 && (rh - w).abs() < 1e-3,
                "a quarter turn must swap the footprint, got ({rw}, {rh})"
            );
        }
        // Half a turn is upright again.
        let (rw, rh) = rolled_view_half_extents(w, h, std::f32::consts::PI);
        assert!((rw - w).abs() < 1e-3 && (rh - h).abs() < 1e-3);
    }

    /// A diagonal roll grows BOTH extents, and rolling either way is the same
    /// footprint.
    ///
    /// The second half is the sign claim in the helper's own docs: the roll is a
    /// render-space angle and the clamp is world-space, a y flip apart, and this
    /// is why that does not matter here.
    #[test]
    fn a_diagonal_roll_grows_both_extents_symmetrically() {
        let (w, h) = (400.0f32, 225.0f32);
        let eighth = HALF_PI / 2.0;
        let (rw, rh) = rolled_view_half_extents(w, h, eighth);
        let expected = (w + h) / 2.0f32.sqrt();
        assert!((rw - expected).abs() < 1e-2, "got {rw}, want {expected}");
        assert!((rh - expected).abs() < 1e-2, "got {rh}, want {expected}");
        assert!(rw > w && rh > h, "a rolled view cannot occupy less");
        assert_eq!(
            rolled_view_half_extents(w, h, eighth),
            rolled_view_half_extents(w, h, -eighth),
            "the footprint must not depend on which way the view rolled"
        );
    }
}

mod observer_roll_continuity_tests {
    use super::*;
    use ambition_camera_presentation::{ease_roll_radians, CameraEaseState, OBSERVER_ROLL_EASE_RAD_PER_S};

    fn world() -> ae::World {
        ae::World::new(
            "roll",
            ae::Vec2::new(4000.0, 2000.0),
            ae::Vec2::ZERO,
            Vec::new(),
        )
    }

    /// One resolve at `down`, through the real snapshot path.
    fn resolve(
        w: &ae::World,
        ease: &mut CameraEaseState,
        down: ae::Vec2,
        transit: Option<CameraChartTransit>,
    ) -> f32 {
        let snap = resolve_follow_camera_snapshot(
            CameraSnapshotResolveInput {
                pull: None,
                policy: None,
                cutscene: None,
                world: w,
                camera_zones: &[],
                focus: CameraFocus2d {
                    center_world: ae::Vec2::new(2000.0, 1000.0),
                    tick_center_world: ae::Vec2::new(2000.0, 1000.0),
                    grounded: false,
                    size: ae::Vec2::new(24.0, 40.0),
                    base_size: ae::Vec2::new(24.0, 40.0),
                    facing: 1.0,
                    velocity_world: ae::Vec2::ZERO,
                    look: 0.0,
                    scale: 1.0,
                },
                base_view: ae::Vec2::new(800.0, 450.0),
                viewport_px: ae::Vec2::new(1600.0, 900.0),
                aspect_policy: Default::default(),
                framing: Default::default(),
                overview_scale: 1.0,
                room_zoom_scale: 1.0,
                overview_camera: false,
                snap_camera: false,
                blink: None,
                dt: 1.0 / 60.0,
                mode: CameraSnapshotResolveMode::Eased,
                extra_clamp_center_world: None,
                chart_transit: transit,
                must_frame_world: None,
                view_box: None,
                ease_tuning: Default::default(),
                screen_framing: None,
                reference_frame: CameraReferenceFrame::SubjectFrame,
                subject_down: Some(down),
            },
            Some(ease),
        );
        snap.rotation_radians
    }

    const DOWN: ae::Vec2 = ae::Vec2::new(0.0, 1.0);
    const UP: ae::Vec2 = ae::Vec2::new(0.0, -1.0);

    /// A GRAVITY FLIP MUST NOT CUT.
    ///
    /// `presented_roll_radians` has no history, so before this the world rotated a half turn in
    /// ONE frame the instant the subject's down axis flipped — which is also what possessing a
    /// body on a different surface did.
    #[test]
    fn a_gravity_flip_turns_the_world_instead_of_cutting_it() {
        let w = world();
        let mut ease = CameraEaseState::default();

        // The view opens ADOPTED, not spun up from zero.
        let settled = resolve(&w, &mut ease, DOWN, None);
        assert_eq!(
            settled,
            observer_roll_radians(CameraReferenceFrame::SubjectFrame, Some(DOWN)),
            "a view must open already oriented"
        );

        // Flip. One frame may only move by one frame's worth.
        let after_one = resolve(&w, &mut ease, UP, None);
        let per_frame = OBSERVER_ROLL_EASE_RAD_PER_S / 60.0;
        assert!(
            (after_one - settled).abs() <= per_frame + 1.0e-4,
            "the world turned {:.3} rad in a single frame — that is the snap this \
             exists to remove (budget {per_frame:.3})",
            (after_one - settled).abs(),
        );

        //  the non-vacuity half: it must actually ARRIVE.
        let target = observer_roll_radians(CameraReferenceFrame::SubjectFrame, Some(UP));
        let mut last = after_one;
        for _ in 0..120 {
            last = resolve(&w, &mut ease, UP, None);
        }
        assert!(
            (last - target).abs() < 1.0e-3,
            "the roll never reached its target: {last} vs {target}"
        );
    }

    /// THE SEAM IS EXEMPT, and that is not an oversight.
    ///
    /// A portal transit's discontinuity is the point — the view presents the
    /// chart's rotation immediately so both sides line up across the seam — so it
    /// must ADOPT rather than ease. Smoothing through it reintroduces exactly the
    /// overshoot C4's composition rule was derived to avoid.
    #[test]
    fn a_chart_transit_is_adopted_whole_rather_than_eased_through() {
        let w = world();
        let mut ease = CameraEaseState::default();
        resolve(&w, &mut ease, DOWN, None);

        let transit = CameraChartTransit {
            observer_roll_at_entry: observer_roll_radians(
                CameraReferenceFrame::SubjectFrame,
                Some(DOWN),
            ),
            chart_roll_radians: std::f32::consts::FRAC_PI_2,
        };
        let presented = resolve(&w, &mut ease, DOWN, Some(transit));
        assert_eq!(
            presented,
            transit.observer_roll_at_entry + transit.chart_roll_radians,
            "the seam must be presented whole, on the frame it is asked for"
        );
        assert_eq!(
            ease.live_observer_roll,
            Some(presented),
            "and the adopted roll must be REMEMBERED, or leaving the transit \
             snaps back to where the view was before the seam"
        );
    }

    /// ±π are the same orientation, so a roll must never take the long way
    /// round to reach an angle it is already at.
    #[test]
    fn easing_takes_the_shortest_way_around_the_circle() {
        use std::f32::consts::PI;
        let dt = 1.0 / 60.0;
        let step = OBSERVER_ROLL_EASE_RAD_PER_S * dt;

        // Just below +π easing to just above -π: 0.02 radians of turn, not a
        // full rotation backwards.
        //
        // Assert angular distance rather than numeric ordering across the ±π wrap.
        let current = PI - 0.01;
        let target = -PI + 0.01;
        let next = ease_roll_radians(current, target, dt);
        let travelled = {
            let mut d = (next - current) % (2.0 * PI);
            if d > PI {
                d -= 2.0 * PI;
            } else if d < -PI {
                d += 2.0 * PI;
            }
            d
        };
        assert!(
            travelled > 0.0,
            "wrapped the wrong way: {current} -> {next} (target {target})"
        );
        assert!(
            travelled.abs() <= step + 1.0e-5,
            "turned {travelled} rad, more than one frame's budget {step}"
        );

        // A change smaller than one frame's step lands exactly, without
        // oscillating past it.
        assert_eq!(ease_roll_radians(0.0, 0.001, dt), 0.001);
    }
}

mod rolled_safe_area_tests {
    use super::*;
    use ambition_platformer2d_shared_tangle::gameplay_presentation::NormalizedScreenRegion;

    /// A region that pins the subject into the TOP band of the SCREEN, so the
    /// camera must move screen-DOWNWARD relative to it. Asymmetric on purpose: a
    /// centred region cannot tell +90° from -90°.
    fn top_band() -> CameraScreenFraming {
        CameraScreenFraming {
            active: true,
            subject_safe_region: NormalizedScreenRegion {
                min: ae::Vec2::new(0.0, 0.0),
                max: ae::Vec2::new(1.0, 0.25),
            },
            subject_padding_px: ae::Vec2::ZERO,
            look_ahead_seconds: 0.0,
        }
    }

    fn framed(roll: f32) -> ae::Vec2 {
        let focus = CameraFocus2d {
            center_world: ae::Vec2::ZERO,
            tick_center_world: ae::Vec2::ZERO,
            grounded: false,
            size: ae::Vec2::new(20.0, 20.0),
            base_size: ae::Vec2::new(20.0, 20.0),
            facing: 1.0,
            velocity_world: ae::Vec2::ZERO,
            look: 0.0,
            scale: 1.0,
        };
        apply_soft_subject_framing(
            ae::Vec2::ZERO,
            ae::Vec2::ZERO,
            focus,
            ae::Vec2::new(800.0, 400.0),
            1.0,
            top_band(),
            roll,
        )
    }

    /// "THE LOWER THIRD" MEANS THE SCREEN'S, NOT THE WORLD'S.
    ///
    /// The safe region is a normalized SCREEN rectangle and was applied in world
    /// axes. Upright the two frames coincide and nothing could tell; rolled — a
    /// gravity flip in `SubjectFrame`, a portal seam — the deadzone protected the
    /// wrong screen edge, and a quarter turn swapped which axis it constrained.
    ///
    ///  the two quarter turns must DISAGREE, which is what makes this a
    /// sign test rather than a "rotation happens somewhere" test. Conjugating a
    /// rotation by the world's y-down/render's y-up reflection negates its angle,
    /// so getting that wrong lands the camera on the opposite side and every
    /// symmetric assertion still passes.
    #[test]
    fn the_safe_region_follows_the_screen_when_the_view_rolls() {
        use std::f32::consts::FRAC_PI_2;

        // Upright: screen-down is world +y, so the camera sits BELOW the subject
        // to push it up the screen.
        let upright = framed(0.0);
        assert!(
            upright.x.abs() < 1.0e-3 && upright.y > 1.0,
            "upright framing should push the camera along world +y, got {upright:?}"
        );
        let distance = upright.y;

        // A quarter turn one way sends the same screen-down along world +x...
        let cw = framed(FRAC_PI_2);
        assert!(
            (cw.x - distance).abs() < 1.0e-2 && cw.y.abs() < 1.0e-2,
            "at +90° the same screen constraint should act along world +x by \
             {distance}, got {cw:?}"
        );

        // ...and the other way along world -x. If these two agreed, the rotation
        // would be signless and the fix would be half-done.
        let ccw = framed(-FRAC_PI_2);
        assert!(
            (ccw.x + distance).abs() < 1.0e-2 && ccw.y.abs() < 1.0e-2,
            "at -90° it should act along world -x by {distance}, got {ccw:?}"
        );
    }

    ///  zero roll is byte-identical to the behaviour that shipped, which is
    /// what makes this safe for every upright view in the game — and what the 68
    /// existing resolve tests are implicitly asserting.
    #[test]
    fn an_upright_view_is_unchanged_by_the_rotation_path() {
        let focus = CameraFocus2d {
            center_world: ae::Vec2::new(100.0, 50.0),
            tick_center_world: ae::Vec2::new(100.0, 50.0),
            grounded: false,
            size: ae::Vec2::new(24.0, 40.0),
            base_size: ae::Vec2::new(24.0, 40.0),
            facing: 1.0,
            velocity_world: ae::Vec2::new(120.0, -30.0),
            look: 0.0,
            scale: 1.0,
        };
        let framing = CameraScreenFraming {
            active: true,
            subject_safe_region: NormalizedScreenRegion {
                min: ae::Vec2::new(0.3, 0.55),
                max: ae::Vec2::new(0.7, 0.9),
            },
            subject_padding_px: ae::Vec2::new(8.0, 12.0),
            look_ahead_seconds: 0.4,
        };
        let desired = ae::Vec2::new(140.0, 20.0);
        let previous = ae::Vec2::new(90.0, 44.0);
        let visible = ae::Vec2::new(640.0, 360.0);

        let rolled_path =
            apply_soft_subject_framing(desired, previous, focus, visible, 1.5, framing, 0.0);

        // The pre-rotation arithmetic, inline, as the shipped version computed it.
        let anchor = focus.stable_center();
        let bias = desired - anchor;
        let half = focus.size.max(focus.base_size) * 0.5 + framing.subject_padding_px.abs() * 1.5;
        let lead = focus.velocity_world * framing.look_ahead_seconds;
        let swept_min = anchor.min(anchor + lead) - half;
        let swept_max = anchor.max(anchor + lead) + half;
        let region = framing.subject_safe_region;
        let low = swept_max + bias - visible * (region.max - ae::Vec2::splat(0.5));
        let high = swept_min + bias - visible * (region.min - ae::Vec2::splat(0.5));
        let expected = ae::Vec2::new(
            previous.x.clamp(low.x, high.x),
            previous.y.clamp(low.y, high.y),
        );

        assert!(
            (rolled_path - expected).length() < 1.0e-3,
            "zero roll changed an upright framing: {rolled_path:?} vs {expected:?}"
        );
    }
}

mod default_framing_calibration_tests {
    /// ⭐ THE CROSS-DOMAIN CALIBRATION GUARD, IN THE ONE PLACE THAT CAN READ BOTH
    /// AUTHORITIES.
    ///
    /// The default framing is derived, not chosen by eye: Jon asked for a more
    /// zoomed-in default and named `pointed_polygon` as the reference. That
    /// character is `body_kind: Standard`, so what a player sees is
    /// `Standard::default_standing_height() / CameraZoomPreset::default().base_view().1`
    /// and the target is Smash-like readability at roughly 14–16% of screen
    /// height.
    ///
    /// ⛔⛔ IT LIVES HERE BECAUSE THE TEST THAT CLAIMED THIS LIVED SOMEWHERE THAT
    /// CANNOT SEE IT. `ambition_persistence` does not depend on
    /// `ambition_characters`, so its version wrote `const
    /// STANDARD_STANDING_HEIGHT: f32 = 48.0` and asserted against its own copy —
    /// while its doc said *"if `Standard`'s standing height changes, this test is
    /// the thing that notices"*. Changing the real authority to 50.0 left it
    /// green. A guard that duplicates the value it is guarding cannot fail for
    /// the reason it exists.
    ///
    /// `ambition_sim_view` depends on both crates and already derives the
    /// snapshot's default view from the preset, so both halves are real reads
    /// here and either one moving reddens this.
    #[test]
    fn the_default_framing_puts_a_standard_humanoid_at_fifteen_percent_of_screen_height() {
        let standing = ambition_characters::actor::character_catalog::CharacterBodyKind::Standard
            .default_standing_height()
            .expect("a Standard body authors a standing height");
        let (_, view_h) =
            ambition_persistence::settings::video::CameraZoomPreset::default().base_view();
        let ratio = standing / view_h;

        assert!(
            (ratio - 0.15).abs() < 0.005,
            "the default framing must put a standard humanoid at ~15% of screen \
             height (Smash-like readability); got {:.1}% from a {standing}-unit \
             body in a {view_h}-unit view",
            ratio * 100.0,
        );
    }

    /// NON-VACUITY: the arithmetic above discriminates. A wider preset that
    /// happens to exist puts the same body materially below the target, so the
    /// assertion is not satisfied by any pair of numbers the workspace contains.
    #[test]
    fn a_wider_preset_would_not_satisfy_the_readability_target() {
        let standing = ambition_characters::actor::character_catalog::CharacterBodyKind::Standard
            .default_standing_height()
            .expect("a Standard body authors a standing height");
        let (_, wide_h) =
            ambition_persistence::settings::video::CameraZoomPreset::Combat.base_view();
        let ratio = standing / wide_h;

        assert!(
            ratio < 0.145,
            "the `Combat` preset must sit outside the target band, or the check \
             above passes for any preset; got {:.1}%",
            ratio * 100.0,
        );
    }
}

/// ⛔⛔ THE `Option` MUST HOLD ACROSS THE VIEW'S WHOLE LIFETIME, not only until
/// the first successful resolve.
///
/// `ResolvedCameraSnapshot` was widened to `Option` so a reader can tell "no
/// frame has been resolved" from "a frame was resolved at the world origin".
/// That promise is kept at spawn by `Default`, and it was broken the moment the
/// resolve ran once: the arm that gives up (no home avatar, no controlled
/// subject, an unframeable cast) returned WITHOUT touching the views, so each
/// one kept the frame from the tick before the subject went away. A reader
/// cannot tell that from a frame resolved this tick, so the defect the `Option`
/// removed from before initialisation reappeared after it — and local views
/// outlive sessions, so the stale frame can bridge a whole lifecycle gap.
///
/// The sequence: cast A → `Some`, cast gone → `None`, a new subject →
/// `Some(B)` ADOPTED rather than eased from A.
mod resolved_snapshot_lifetime_tests {
    use super::*;
    use bevy::prelude::*;

    fn app_with_a_framed_cast() -> App {
        let mut app = App::new();
        app.add_plugins(bevy::time::TimePlugin);
        app.init_resource::<ambition_platformer2d_shared_tangle::camera_ease::CameraDebugView>();
        app.init_resource::<ambition_persistence::settings::UserSettings>();
        app.init_resource::<ambition_platformer2d_shared_tangle::camera_ease::CameraEaseTuning>();
        app.init_resource::<ambition_platformer2d_shared_tangle::markers::ControlledSubject>();
        app.init_resource::<ambition_platformer2d_shared_tangle::markers::FramedCast>();
        app.add_plugins(CameraObservationPlugin);

        let world = ae::World::new(
            "lifetime",
            ae::Vec2::new(4_000.0, 4_000.0),
            ae::Vec2::ZERO,
            Vec::new(),
        );
        ambition_platformer2d_shared_tangle::lifecycle::insert_live_room_component(
            app.world_mut(),
            ae::RoomGeometry(world.clone()),
        );
        ambition_platformer2d_world::rooms::insert_room_set(
            app.world_mut(),
            ambition_platformer2d_world::rooms::RoomSet::from_parts_or_panic(
                "lifetime",
                vec![ambition_platformer2d_world::rooms::RoomSpec::new(
                    "lifetime",
                    world,
                )],
                Vec::new(),
            ),
        );
        app
    }

    /// A body the cast can frame, at `at`.
    fn cast_member(app: &mut App, at: ae::Vec2) -> Entity {
        let mut kin = ambition_platformer2d_core::BodyKinematics::default();
        kin.pos = at;
        kin.canonical_size = ae::Vec2::new(24.0, 40.0);
        app.world_mut().spawn(kin).id()
    }

    fn frame_of(app: &App) -> Option<ResolvedCameraFrame> {
        let mut views = app
            .world()
            .iter_entities()
            .filter_map(|entity| entity.get::<ResolvedCameraSnapshot>());
        let view = views.next().expect("the plugin spawns one view");
        assert!(views.next().is_none(), "one view in this fixture");
        view.frame().cloned()
    }

    /// A view that names its own body eases over that body's blink, and frames
    /// a body at half scale at its middle, as the shared view does.
    #[test]
    fn a_named_body_brings_its_own_blink_and_scale() {
        use crate::local_view::ViewSubject;
        let seen = |blinks: bool| {
            let mut app = app_with_a_framed_cast();
            let body = cast_member(&mut app, ae::Vec2::new(1000.0, 2000.0));
            let mut state = ambition_platformer2d_shared_tangle::camera_ease::PlayerBlinkCameraState::default();
            app.world_mut().entity_mut(body).insert(state);
            let view = app.world().iter_entities().find(|entity| entity.contains::<ResolvedCameraSnapshot>()).unwrap().id();
            app.world_mut().entity_mut(view).insert(ViewSubject(body));
            for _ in 0..3 { app.update(); }
            if blinks {
                state.start_blink(ae::Vec2::new(1000.0, 2000.0));
                app.world_mut().entity_mut(body).insert(state);
            }
            app.world_mut().get_mut::<ae::BodyKinematics>(body).unwrap().pos.x = 1400.0;
            app.update();
            frame_of(&app).unwrap().snapshot.center_world.x
        };
        assert!((seen(false) - 1400.0).abs() < 1.0, "a body that was put there is followed at once");
        assert!(seen(true) < 1300.0, "a blink eases: {}", seen(true));

        // The view of a small body is that much smaller, so the subject keeps
        // its place in the frame. A crouch would move it.
        let above = |scale: f32| {
            let mut app = app_with_a_framed_cast();
            let body = cast_member(&mut app, ae::Vec2::new(1000.0, 2000.0));
            let mut kin = *app.world().get::<ae::BodyKinematics>(body).unwrap();
            let base_size = kin.canonical_size;
            kin.material = ae::frame::BodyMaterial::new(scale, bevy::math::Mat2::IDENTITY).unwrap();
            app.world_mut().entity_mut(body).insert((kin, crate::pose_view::BodyPoseView { base_size, ..Default::default() }));
            let view = app.world().iter_entities().find(|entity| entity.contains::<ResolvedCameraSnapshot>()).unwrap().id();
            app.world_mut().entity_mut(view).insert(ViewSubject(body));
            for _ in 0..3 { app.update(); }
            2000.0 - frame_of(&app).unwrap().snapshot.center_world.y
        };
        assert!((above(0.5) - above(1.0) * 0.5).abs() < 0.01, "{} of {}", above(0.5), above(1.0));
    }

    /// The scene's direction of a live room directs the shared snapshot of
    /// that room only. Which scene directs which room is playback's
    /// (`publish_scene_presentation`).
    #[test]
    fn a_cutscene_directs_the_shared_snapshot_only_in_its_room() {
        use ambition_platformer2d_shared_tangle::lifecycle::{SceneCamera, ScenePresentation};
        let here =
            ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance::ACTIVATION.ordinal();
        for (directed, expected) in [(here, 1400.0), (here + 1, 1000.0)] {
            let mut app = app_with_a_framed_cast();
            let subject = cast_member(&mut app, ae::Vec2::new(1000.0, 2000.0));
            app.world_mut()
                .resource_mut::<ambition_platformer2d_shared_tangle::markers::FramedCast>()
                .0 = vec![subject];
            let pan = SceneCamera { from: None, to: Some([1400.0, 2000.0]), progress: 1.0, zoom: None };
            app.insert_resource(ScenePresentation { cameras: vec![(directed, pan)], lines: Vec::new() });
            for _ in 0..3 {
                app.update();
            }
            let snapshot = frame_of(&app).unwrap().snapshot;
            assert!((snapshot.center_world.x - expected).abs() < 0.001);
            assert_eq!(snapshot.director_applied, directed == here);
            assert_eq!(snapshot.unpadded_center_world, snapshot.center_world);
        }
    }

    /// A match frames its cast whoever is seated in it. The home avatar is a
    /// member, not the subject: with a primary player at one end of the room
    /// and a CPU seat at the other, the frame holds both (human play got the
    /// single-body follow before this).
    #[test]
    fn a_declared_cast_is_framed_even_when_a_primary_player_is_seated() {
        let mut app = app_with_a_framed_cast();
        let human = cast_member(&mut app, ae::Vec2::new(1_000.0, 2_000.0));
        app.world_mut().entity_mut(human).insert((
            ambition_platformer2d_shared_tangle::markers::PlayerEntity,
            ambition_platformer2d_shared_tangle::markers::PrimaryPlayer,
            ae::BodyBaseSize { base_size: ae::Vec2::new(24.0, 40.0) },
            ambition_platformer2d_shared_tangle::camera_ease::PlayerBlinkCameraState::default(),
        ));
        let cpu = cast_member(&mut app, ae::Vec2::new(2_200.0, 2_000.0));
        app.world_mut()
            .resource_mut::<ambition_platformer2d_shared_tangle::markers::FramedCast>()
            .0 = vec![human, cpu];
        for _ in 0..3 {
            app.update();
        }
        let frame = frame_of(&app).expect("a cast resolves a frame");
        let centre = frame.snapshot.center_world;
        let half = frame.snapshot.visible_view * 0.5;
        for (who, x) in [("the human", 1_000.0), ("the cpu", 2_200.0)] {
            assert!(
                (x - centre.x).abs() <= half.x,
                "{who} at x {x} is outside a {:.0}-wide frame centred {:.0}: the avatar was followed alone",
                half.x * 2.0,
                centre.x
            );
        }
    }

    /// A HUMAN SEAT DOES NOT MOVE THE FRAME. Two, three and four fighters at
    /// the same places frame the same centre and size whether a seat is
    /// driven by the player (`ControlledSubject`) or nobody is: the controlled
    /// body is a member of the cast, and following it alone is the
    /// single-subject camera's rule.
    #[test]
    fn a_controlled_seat_frames_the_same_cast_as_a_cpu_seat() {
        let spots = [
            ae::Vec2::new(1_000.0, 2_000.0),
            ae::Vec2::new(1_600.0, 1_900.0),
            ae::Vec2::new(1_250.0, 1_700.0),
            ae::Vec2::new(1_450.0, 2_000.0),
        ];
        for fighters in 2..=4 {
            let frame = |controlled: bool| {
                let mut app = app_with_a_framed_cast();
                let cast: Vec<_> = spots[..fighters].iter().map(|at| cast_member(&mut app, *at)).collect();
                app.world_mut()
                    .resource_mut::<ambition_platformer2d_shared_tangle::markers::FramedCast>()
                    .0 = cast.clone();
                if controlled {
                    app.world_mut()
                        .resource_mut::<ambition_platformer2d_shared_tangle::markers::ControlledSubject>()
                        .0 = Some(cast[0]);
                }
                for _ in 0..3 {
                    app.update();
                }
                frame_of(&app).expect("a cast resolves a frame").snapshot
            };
            let (cpu, human) = (frame(false), frame(true));
            assert!(
                (cpu.center_world - human.center_world).length() < 0.01,
                "{fighters} fighters: the frame centred {:?} with CPUs and {:?} with a human in seat 0",
                cpu.center_world,
                human.center_world
            );
            assert!(
                (cpu.visible_view - human.visible_view).length() < 0.01,
                "{fighters} fighters: the frame is {:?} with CPUs and {:?} with a human",
                cpu.visible_view,
                human.visible_view
            );
        }
    }

    #[test]
    fn a_companion_stays_visible_only_in_views_of_its_subject() {
        let mut app = app_with_a_framed_cast();
        let subject = cast_member(&mut app, ae::Vec2::new(2000.0, 2000.0));
        let companion = cast_member(&mut app, ae::Vec2::new(1300.0, 1600.0));
        app.world_mut().entity_mut(companion).insert(FrameAlongside::body(Some(subject), 1000.0));
        app.world_mut()
            .resource_mut::<ambition_platformer2d_shared_tangle::markers::ControlledSubject>()
            .0 = Some(subject);
        app.update();
        let paired = frame_of(&app).expect("the subject has a view").snapshot;
        for entity in [subject, companion] {
            let kin = app.world().get::<ambition_platformer2d_core::BodyKinematics>(entity).unwrap();
            let extent = (kin.pos - paired.center_world).abs() + kin.size() * 0.5;
            assert!(extent.x <= paired.visible_view.x * 0.5 + 0.01);
            assert!(extent.y <= paired.visible_view.y * 0.5 + 0.01);
        }
        let other = cast_member(&mut app, ae::Vec2::new(2000.0, 2000.0));
        app.world_mut()
            .resource_mut::<ambition_platformer2d_shared_tangle::markers::ControlledSubject>()
            .0 = Some(other);
        app.update();
        let alone = frame_of(&app).expect("the other subject has a view").snapshot;
        assert!(alone.visible_view.x < paired.visible_view.x);
        assert!(alone.visible_view.y < paired.visible_view.y);
    }

    #[test]
    fn a_distant_companion_does_not_expand_the_subjects_view() {
        let mut app = app_with_a_framed_cast();
        let subject = cast_member(&mut app, ae::Vec2::new(2000.0, 2000.0));
        let companion = cast_member(&mut app, ae::Vec2::new(300.0, 300.0));
        app.world_mut().entity_mut(companion).insert(FrameAlongside::body(Some(subject), 1000.0));
        app.world_mut().resource_mut::<ambition_platformer2d_shared_tangle::markers::ControlledSubject>().0 = Some(subject);
        app.update();
        let distant = frame_of(&app).unwrap().snapshot;
        app.world_mut().entity_mut(companion).remove::<FrameAlongside>();
        app.update();
        let alone = frame_of(&app).unwrap().snapshot;
        assert_eq!(distant.visible_view, alone.visible_view);
        assert_eq!(distant.center_world, alone.center_world);
    }

    #[test]
    fn a_view_says_none_again_when_its_cast_goes_away_and_adopts_the_next_subject() {
        let mut app = app_with_a_framed_cast();
        assert!(
            frame_of(&app).is_none(),
            "premise: a view that has resolved nothing publishes no frame"
        );

        // ── cast A, far to the left ──────────────────────────────────────────
        let a = cast_member(&mut app, ae::Vec2::new(-900.0, 0.0));
        app.world_mut()
            .resource_mut::<ambition_platformer2d_shared_tangle::markers::FramedCast>()
            .0 = vec![a];
        app.update();
        let framed_a = frame_of(&app).expect("a framed cast resolves a frame");
        assert!(
            framed_a.follow_world.x < -400.0,
            "premise: the view followed cast A to {}",
            framed_a.follow_world
        );

        // ── the cast goes away ───────────────────────────────────────────────
        app.world_mut()
            .resource_mut::<ambition_platformer2d_shared_tangle::markers::FramedCast>()
            .0
            .clear();
        app.world_mut().entity_mut(a).despawn();
        app.update();
        assert!(
            frame_of(&app).is_none(),
            "nothing is being framed, and a view that publishes `Some` here is \
             telling every reader that the frame from the tick before the cast \
             went away was resolved this tick"
        );

        // ── a home avatar appears, far to the right ──────────────────────────
        //
        // ⭐ A HOME AVATAR RATHER THAN A SECOND CAST, and that is what makes the
        // ease reset observable. The cast arm carries `must_frame_world` — the
        // declared box the view MUST cover — so a cast is adopted by the clamp
        // whatever the ease state says. The single-subject follow has no such
        // constraint: its centre is purely the eased target, so a view still
        // holding `target_initialized` from before the gap opens on the cast's
        // last position and creeps toward the avatar. Which is the whole reason
        // the ease is reset with the snapshot: a view that has published no
        // frame has nothing to interpolate FROM.
        let home = {
            let mut kin = ambition_platformer2d_core::BodyKinematics::default();
            kin.pos = ae::Vec2::new(900.0, 0.0);
            kin.canonical_size = ae::Vec2::new(24.0, 40.0);
            app.world_mut()
                .spawn((
                    kin,
                    ae::BodyBaseSize { base_size: kin.size() },
                    ambition_platformer2d_shared_tangle::camera_ease::PlayerBlinkCameraState::default(),
                    ambition_platformer2d_shared_tangle::markers::PlayerEntity,
                    ambition_platformer2d_shared_tangle::markers::PrimaryPlayer,
                ))
                .id()
        };
        let _ = home;
        app.update();
        let framed_b = frame_of(&app).expect("the home avatar resolves a frame");
        assert!(
            framed_b.follow_world.x > 400.0,
            "the avatar sits at +900 and the view is following {}",
            framed_b.follow_world
        );
        assert!(
            framed_b.snapshot.center_world.x > 400.0,
            "the first frame after the gap is ADOPTED, not interpolated from a \
             target that predates it: the camera centre resolved to {}. Nothing \
             else snaps here — the room did not change, there is no blink, and a \
             DIFFERENT subject is explicitly not a teleport — so the only thing \
             that can open the view on the avatar is the ease reset that went \
             with the `None`.",
            framed_b.snapshot.center_world
        );
    }

    /// ⭐ Q86: A FRAMED CAST ASKS FOR A COMPOSITION, NOT ONLY A FLOOR.
    ///
    /// Two fighters that stand close ask for a view smaller than the authored
    /// one, so the view zooms in. Two that stand on top of each other ask
    /// for less than the hard bound, and the bound clamps the target. The
    /// control is a wide cast: the view grows to hold it, as it did before.
    #[test]
    fn a_cast_that_closes_in_zooms_the_view_in_down_to_the_hard_bound() {
        let view_for = |gap: f32| {
            let mut app = app_with_a_framed_cast();
            let a = cast_member(&mut app, ae::Vec2::new(-gap / 2.0, 0.0));
            let b = cast_member(&mut app, ae::Vec2::new(gap / 2.0, 0.0));
            app.world_mut()
                .resource_mut::<ambition_platformer2d_shared_tangle::markers::FramedCast>()
                .0 = vec![a, b];
            app.update();
            frame_of(&app).expect("a framed cast resolves a frame").snapshot.base_view
        };
        let (w, h) = ambition_persistence::settings::UserSettings::default()
            .video
            .camera_zoom
            .base_view();
        let authored = ae::Vec2::new(w, h);

        // The cast box is the gap plus one body (24 wide) plus the margin.
        let close_gap = 0.9 * authored.x - 24.0 - CAST_FRAMING_MARGIN * 2.0;
        let close = view_for(close_gap);
        assert!(
            (close.x - 0.9 * authored.x).abs() < 0.5 && (close.y - 0.9 * authored.y).abs() < 0.5,
            "a cast that fills 0.9 of the authored width asks for 0.9 of the view: {close} \
             (authored {authored})"
        );

        let together = view_for(0.0);
        assert!(
            (together - authored * CAST_FRAMING_MIN_VIEW_SCALE).length() < 0.5,
            "a cast at one spot is clamped by the hard bound: {together}"
        );

        let wide = view_for(2.0 * authored.x);
        assert!(
            wide.x > authored.x * 2.0,
            "control: a wide cast grows the view to hold it: {wide}"
        );
    }
}

mod zone_blend_tests {
    use super::*;
    use ambition_camera_presentation::CameraEaseState;

    fn zone(id: &str, x0: f32, x1: f32, offset: f32, zoom: Option<f32>, clamp: CameraClampMode) -> CameraZoneSpec {
        CameraZoneSpec {
            composition: Default::default(),
            id: id.into(),
            name: id.into(),
            aabb: ae::Aabb::new(ae::Vec2::new((x0 + x1) * 0.5, 1880.0), ae::Vec2::new((x1 - x0) * 0.5, 424.0)),
            priority: 0,
            zoom,
            target_offset: ae::Vec2::new(offset, 0.0),
            easing_hz: None,
            cinematic_lock: false,
            clamp_mode: clamp,
            scroll_policy: CameraScrollPolicy::Free,
        }
    }

    /// A body flies up at full speed through a region whose zoom goes from 2
    /// to 11 with its height. With the region's `zoom_hz` the zoom keeps up;
    /// at the view's own rate it falls far behind (the control).
    #[test]
    fn a_region_with_its_own_zoom_rate_keeps_up_with_a_fast_body() {
        let world = ae::World::new("sky", ae::Vec2::new(8000.0, 8000.0), ae::Vec2::ZERO, Vec::new());
        let behind = |zoom_hz: Option<f32>| {
            let mut zones = [
                zone("space", 0.0, 8000.0, 0.0, Some(11.0), CameraClampMode::None),
                zone("road", 0.0, 8000.0, 0.0, Some(2.0), CameraClampMode::None),
            ];
            for zone in &mut zones {
                zone.aabb = ae::aabb_from_min_size(ae::Vec2::ZERO, ae::Vec2::new(8000.0, 8000.0));
                zone.composition.zoom_hz = zoom_hz;
            }
            zones[1].aabb = ae::aabb_from_min_size(ae::Vec2::new(0.0, 5400.0), ae::Vec2::new(8000.0, 2600.0));
            zones[1].priority = zones[0].priority + 1;
            zones[1].composition.selection = ambition_platformer2d_world::rooms::CameraRegionSelection::BlendY;
            zones[1].composition.blend_width = 2250.0;
            let mut ease = CameraEaseState::default();
            let mut worst = 0.0f32;
            for k in 0..240 {
                let at = ae::Vec2::new(4000.0, 7900.0 - 760.0 / 60.0 * k as f32);
                let resolve = |mode, ease: Option<&mut CameraEaseState>| {
                    resolve_follow_camera_snapshot(
                        CameraSnapshotResolveInput {
                            pull: None,
                            policy: None,
                            cutscene: None,
                            world: &world,
                            camera_zones: &zones,
                            focus: CameraFocus2d { center_world: at, tick_center_world: at, grounded: false, size: ae::Vec2::new(30.0, 48.0), base_size: ae::Vec2::new(30.0, 48.0), facing: 1.0, velocity_world: ae::Vec2::new(0.0, -760.0), look: 0.0, scale: 1.0 },
                            base_view: default_base_view(),
                            viewport_px: ae::Vec2::new(1280.0, 720.0),
                            aspect_policy: CameraAspectPolicy::FixedHeight,
                            framing: CameraFramingPreset::default(),
                            overview_scale: 1.0,
                            room_zoom_scale: 1.0,
                            overview_camera: false,
                            snap_camera: false,
                            blink: None,
                            dt: 1.0 / 60.0,
                            mode,
                            extra_clamp_center_world: None,
                            chart_transit: None,
                            must_frame_world: None,
                            view_box: None,
                            screen_framing: None,
                            reference_frame: CameraReferenceFrame::default(),
                            subject_down: None,
                            ease_tuning: Default::default(),
                        },
                        ease,
                    )
                    .zoom_multiplier
                };
                let goal = resolve(CameraSnapshotResolveMode::Instant, None);
                let shown = resolve(CameraSnapshotResolveMode::Eased, Some(&mut ease));
                worst = worst.max((goal - shown).abs());
            }
            worst
        };
        let (own, control) = (behind(Some(12.0)), behind(None));
        assert!(own < 1.0, "the zoom falls {own} behind");
        assert!(control > 2.0, "control: at the view's rate it does not fall behind: {control}");
    }

    /// A body walks out of an arena (a clamped zone, at the legacy breath
    /// zoom) into a gallery (no clamp, its own zoom and a look-ahead), as out
    /// of the Inugami's throne room. The two frame it 400 units apart; the
    /// camera goes from one to the other as the body goes, and its step changes
    /// smoothly from tick to tick: no hold, no jump. (The arena's own clamp
    /// stops the camera at its edge before that, as a room's edge does.)
    #[test]
    fn walking_out_of_an_arena_the_camera_never_steps() {
        let world = ae::World::new("throne", ae::Vec2::new(9600.0, 2304.0), ae::Vec2::ZERO, Vec::new());
        let mut zones = [
            zone("throne", 0.0, 1920.0, 0.0, None, CameraClampMode::ZoneBounds),
            zone("gallery", 1920.0, 4480.0, 160.0, Some(0.85), CameraClampMode::default()),
        ];
        for zone in &mut zones {
            zone.composition.selection = ambition_platformer2d_world::rooms::CameraRegionSelection::BlendEdge;
            zone.composition.blend_width = 512.0;
        }
        let mut ease = CameraEaseState::default();
        let mut last: Option<ae::Vec2> = None;
        let mut last_step: Option<ae::Vec2> = None;
        let mut jerk = 0.0f32;
        for k in 0..200 {
            let x = 1500.0 + 5.0 * k as f32;
            let at = ae::Vec2::new(x, 2180.0);
            let snap = resolve_follow_camera_snapshot(
                CameraSnapshotResolveInput {
                    pull: None,
                    policy: None,
                    cutscene: None,
                    world: &world,
                    camera_zones: &zones,
                    focus: CameraFocus2d { center_world: at, tick_center_world: at, grounded: false, size: ae::Vec2::new(30.0, 48.0), base_size: ae::Vec2::new(30.0, 48.0), facing: 1.0, velocity_world: ae::Vec2::new(300.0, 0.0), look: 0.0, scale: 1.0 },
                    base_view: default_base_view(),
                    viewport_px: ae::Vec2::new(1280.0, 720.0),
                    aspect_policy: CameraAspectPolicy::FixedHeight,
                    framing: CameraFramingPreset::default(),
                    overview_scale: 1.0,
                    room_zoom_scale: 1.0,
                    overview_camera: false,
                    snap_camera: false,
                    blink: None,
                    dt: 1.0 / 60.0,
                    mode: CameraSnapshotResolveMode::Eased,
                    extra_clamp_center_world: None,
                    chart_transit: None,
                    must_frame_world: None,
                    view_box: None,
                    screen_framing: None,
                    reference_frame: CameraReferenceFrame::default(),
                    subject_down: None,
                    ease_tuning: Default::default(),
                },
                Some(&mut ease),
            );
            if let Some(l) = last {
                let step = snap.center_world - l;
                // From where the arena's clamp has stopped the camera, through
                // the hand-over to the gallery.
                if let Some(before) = last_step.filter(|_| x > 1650.0) {
                    jerk = jerk.max((step - before).length());
                }
                last_step = Some(step);
            }
            last = Some(snap.center_world);
        }
        // The body steps 5 a tick; at the old hand-over the camera held still
        // for a tick and then went on at 14.
        assert!(jerk < 1.5, "the camera's step changed by {jerk} in one tick");
    }
}

mod held_look_tests {
    use super::*;

    fn centre_y(look: f32, subject_down: Option<ae::Vec2>) -> f32 {
        let world = ae::World::new("look", ae::Vec2::new(4000.0, 4000.0), ae::Vec2::ZERO, Vec::new());
        let at = ae::Vec2::new(2000.0, 2000.0);
        resolve_follow_camera_snapshot(
            CameraSnapshotResolveInput {
                pull: None,
                policy: None,
                cutscene: None,
                world: &world,
                camera_zones: &[],
                focus: CameraFocus2d {
                    center_world: at,
                    tick_center_world: at,
                    grounded: false,
                    size: ae::Vec2::new(24.0, 40.0),
                    base_size: ae::Vec2::new(24.0, 40.0),
                    facing: 1.0,
                    velocity_world: ae::Vec2::ZERO,
                    look,
                    scale: 1.0,
                },
                base_view: ae::Vec2::new(480.0, 270.0),
                viewport_px: ae::Vec2::new(480.0, 270.0),
                aspect_policy: CameraAspectPolicy::FixedHeight,
                framing: CameraFramingPreset::default(),
                overview_scale: 1.0,
                room_zoom_scale: 1.0,
                overview_camera: false,
                snap_camera: true,
                blink: None,
                dt: 1.0 / 60.0,
                mode: CameraSnapshotResolveMode::Instant,
                extra_clamp_center_world: None,
                chart_transit: None,
                must_frame_world: None,
                view_box: None,
                ease_tuning: CameraEaseTuning::default(),
                screen_framing: None,
                reference_frame: Default::default(),
                subject_down,
            },
            None,
        )
        .center_world
        .y
    }

    /// A glance does nothing; a held look leans the view by its share of the
    /// view's height, up for up and down for down, and no further.
    #[test]
    fn a_look_held_past_the_beat_leans_the_view_that_way() {
        assert_eq!(camera_look(-0.3), 0.0, "a glance must not move the view");
        assert_eq!(camera_look(0.3), 0.0);
        assert_eq!(camera_look(-(LOOK_DELAY_SECS + LOOK_RAMP_SECS)), -1.0);
        assert_eq!(camera_look(LOOK_DELAY_SECS + 10.0), 1.0);
        let half = camera_look(LOOK_DELAY_SECS + LOOK_RAMP_SECS * 0.5);
        assert!(half > 0.0 && half < 1.0, "the look ramps in, got {half}");

        let level = centre_y(0.0, None);
        let lean = LOOK_SHARE_OF_VIEW * 270.0;
        assert!((centre_y(-1.0, None) - (level - lean)).abs() < 0.5, "up is world -y");
        assert!((centre_y(1.0, None) - (level + lean)).abs() < 0.5, "down is world +y");
        // Under flipped gravity his down is world -y, so his look down is too.
        assert!((centre_y(1.0, Some(-ae::Vec2::Y)) - (level - lean)).abs() < 0.5);
    }
}

mod still_view_tests {
    use super::*;

    const BASE: ae::Vec2 = ae::Vec2::new(480.0, 270.0);

    fn zoomed(room: ae::Vec2, at: ae::Vec2) -> CameraSnapshot2d {
        let world = ae::World::new("still", room, ae::Vec2::ZERO, Vec::new());
        let zone = CameraZoneSpec {
            composition: Default::default(),
            id: "far".into(),
            name: "far".into(),
            aabb: ae::Aabb::new(room * 0.5, room * 0.5),
            priority: 0,
            zoom: Some(2.0),
            target_offset: ae::Vec2::ZERO,
            easing_hz: None,
            cinematic_lock: false,
            clamp_mode: CameraClampMode::RoomBounds,
            scroll_policy: Default::default(),
        };
        still_view(&world, &[zone], at, StillLens {
            base_view: BASE,
            viewport_px: BASE * 2.0,
            aspect_policy: CameraAspectPolicy::FixedHeight,
            framing: CameraFramingPreset::Centered,
            ease_tuning: CameraEaseTuning::default(),
            reference_frame: CameraReferenceFrame::WorldFixed,
            subject_down: None,
        })
    }

    #[test]
    fn a_player_in_a_zone_of_zoom_2_sees_twice_as_far() {
        let view = zoomed(ae::Vec2::new(4000.0, 2000.0), ae::Vec2::new(2000.0, 1000.0));
        assert_eq!(view.active_camera_zone.as_deref(), Some("far"));
        assert!((view.visible_view - BASE * 2.0).length() < 0.5, "{:?}", view.visible_view);
    }

    #[test]
    fn the_view_stops_at_the_edge_of_the_room() {
        let view = zoomed(ae::Vec2::new(4000.0, 2000.0), ae::Vec2::new(20.0, 1980.0));
        let half = view.visible_view * 0.5;
        assert!((view.center_world - ae::Vec2::new(half.x, 2000.0 - half.y)).length() < 0.5, "{view:?}");
    }
}
