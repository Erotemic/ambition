use super::*;
use crate::color::{PortalChannel, PortalChannelColor};

/// The transfer at a crossing `center` reached at the start of the tick.
fn transfer_at(center: Vec2, vel: Vec2, enter: PlacedPortal, exit: PlacedPortal, tuning: &PortalTuning)
    -> Result<PortalTransfer, ae::frame::NumericFault> {
    PortalTransfer::at_crossing(PortalCrossing {
        root: ae::frame::RootCrossing { point: center, toi: 0.0, world_time: 0.0, aperture: enter.aperture() },
        exit: exit.aperture(), entry_channel: enter.channel, exit_channel: exit.channel,
        entry_step: enter.step, exit_step: exit.step, convention: enter.convention,
    }, center, vel, ae::frame::BodyMaterial::IDENTITY, tuning, ae::frame::thread::ClockRate::SHARED)
}

/// The crossing a motion owner takes in a recorded step (a flying item, a
/// shot): the first root crossing of the record, transferred where the root
/// reached the mouth, at the body's velocity.
fn swept(body: ae::BodyKinematics, record: ae::SweepSample, portals: &[PlacedPortal], tuning: &PortalTuning) -> Option<PortalTransfer> {
    let domain = body.canonical_material().unwrap();
    let cast = record.material_cast(&domain).unwrap();
    let hit = first_portal_crossing_through(&cast, portals, None, 1.0).unwrap()?;
    Some(PortalTransfer::at_crossing(hit, hit.root.point, body.vel, record.material, tuning, ae::frame::thread::ClockRate::SHARED).unwrap())
}

fn floor(channel: PortalChannel, pos: Vec2) -> PlacedPortal {
    PlacedPortal::fixed(
        channel,
        pos,
        Vec2::new(0.0, -1.0),
        crate::PORTAL_OPENING_HALF,
    ).unwrap()
}

const PURPLE: PortalChannel = PortalChannel::Authored(PortalChannelColor::Purple);
const YELLOW: PortalChannel = PortalChannel::Authored(PortalChannelColor::Yellow);

/// The host moves the portal by `delta` and publishes velocity `vel`.
fn hosted_moving(mut portal: PlacedPortal, delta: Vec2, vel: Vec2) -> PlacedPortal {
    portal.host = crate::PortalHost::Face {
        face: ae::GeoFaceRef::new(ae::GeoId::anon(), ae::Face::Top, 0.0),
        lift: 0.0,
    };
    portal.step.origin = portal.pos - delta;
    portal.step.displacement = delta;
    portal.vel = vel;
    portal
}

/// "Scoop": a moving aperture that sweeps over a stationary body transits
/// it. The relative segment is nonzero, although the body did not move.
#[test]
fn a_moving_portal_scoops_a_stationary_body() {
    // A rising floor aperture (e.g. on an elevator) sweeps up past a still
    // body's center: in the aperture's frame, the body crossed front→behind.
    let enter = hosted_moving(
        floor(PURPLE, Vec2::new(100.0, 288.0)), // rose from y=300
        Vec2::new(0.0, -12.0),
        Vec2::new(0.0, -720.0),
    );
    let exit = floor(YELLOW, Vec2::new(500.0, 600.0));
    let portals = [enter, exit];
    let center = Vec2::new(100.0, 294.0); // stationary body, plane rose past it
    let step = swept(ambition_platformer2d_core::BodyKinematics { pos: center, canonical_size: Vec2::new(24.0, 40.0), vel: Vec2::ZERO, ..Default::default() },
        ae::SweepSample { tick: 0, restriction: Default::default(), turn: None, down: Vec2::ZERO, travel: Default::default(), time: [0.0, 1.0],
            prev: center,
            vel: Vec2::ZERO, curr: center, material: Default::default(), half: Vec2::ZERO }, // no body motion
        &portals,
        &PortalTuning::default(),);
    match step {
        Some(transfer) => {
                let pos = transfer.exit_pos;
                let vel = transfer.exit_vel;
            // Emerges at the exit's image of the crossing, moving out of the
            // exit face with the aperture-relative approach speed.
            assert!((pos.x - 500.0).abs() < 60.0, "exit x, got {pos:?}");
            assert!(
                vel.dot(Vec2::new(0.0, -1.0)) > 0.0,
                "exits OUT of the exit face, got {vel:?}"
            );
        }
        other => panic!("expected the scoop to Transfer, got {other:?}"),
    }
}

/// A portal that turns in place (a plank spinning about the portal's
/// center) sweeps its far end into a still body. Its center does not move, so
/// a sweep that only follows the portal's travel saw no motion and the body
/// was left behind the plank. In the portal's own frame the body crossed the
/// plane, and it leaves with the surface's speed at that point, `spin × r`.
#[test]
fn a_turning_portal_scoops_a_still_body_and_gives_it_its_surface_speed() {
    let turn: f32 = -0.2; // this tick; its right end rises
    let dt = 1.0 / 60.0;
    let mut enter = hosted_moving(floor(PURPLE, Vec2::new(100.0, 300.0)), Vec2::ZERO, Vec2::ZERO);
    let (sin, cos) = turn.sin_cos();
    enter.turn_to(Vec2::new(sin, -cos));
    enter.spin = turn / dt;
    enter.step.turn = turn;
    enter.pivot = enter.pos;
    let exit = floor(YELLOW, Vec2::new(500.0, 600.0));
    let portals = [enter.clone(), exit];
    // 30 px along the plank and 2 px above it at the start of the tick.
    let center = Vec2::new(130.0, 298.0);
    let step = swept(ambition_platformer2d_core::BodyKinematics { pos: center, canonical_size: Vec2::new(8.0, 8.0), vel: Vec2::ZERO, ..Default::default() },
        ae::SweepSample { tick: 0, restriction: Default::default(), turn: None, down: Vec2::ZERO, travel: Default::default(), time: [0.0, 1.0], prev: center, vel: Vec2::ZERO, curr: center, material: Default::default(), half: Vec2::ZERO },
        &portals,
        &PortalTuning::default(),);
    match step {
        Some(transfer) => {
                let vel = transfer.exit_vel;
            let surface = enter.frame().velocity_at(center).length();
            assert!(vel.dot(Vec2::new(0.0, -1.0)) > 0.0, "out of the exit face: {vel:?}");
            assert!(
                (vel.length() - surface).abs() < 1.0,
                "leaves at the surface speed {surface}: {vel:?}"
            );
        }
        other => panic!("expected the turning plank to take the body, got {other:?}"),
    }
}

/// A body moving with its aperture (on the same host) has a zero relative
/// segment, so no swept transfer happens.
#[test]
fn a_body_co_moving_with_the_aperture_never_swept_transfers() {
    let delta = Vec2::new(0.0, 12.0);
    let enter = hosted_moving(
        floor(PURPLE, Vec2::new(100.0, 300.0)),
        delta,
        Vec2::new(0.0, 720.0),
    );
    let exit = floor(YELLOW, Vec2::new(500.0, 600.0));
    let portals = [enter, exit];
    // Body 60px above the opening (outside the capture box), riding the
    // same host: it moved by exactly the aperture's delta this frame.
    let center = Vec2::new(100.0, 240.0);
    let step = swept(ambition_platformer2d_core::BodyKinematics { pos: center, canonical_size: Vec2::new(24.0, 40.0), vel: Vec2::new(0.0, 720.0), ..Default::default() },
        ae::SweepSample { tick: 0, restriction: Default::default(), turn: None, down: Vec2::ZERO, travel: Default::default(), time: [0.0, 1.0],
            prev: center - delta,
            vel: Vec2::new(0.0, 720.0), curr: center, material: Default::default(), half: Vec2::ZERO },
        &portals,
        &PortalTuning::default(),);
    assert!(
        step.is_none(),
        "co-moving body must not transit, got {step:?}"
    );
}

/// Galilean transfer: velocity maps relative to the entry aperture and adds
/// the exit aperture's motion. The min-exit-speed floor applies in the exit's
/// rest frame.
#[test]
fn transfer_velocity_composes_galilean_and_floors_in_the_exit_rest_frame() {
    let tuning = PortalTuning::default();
    // Entry aperture rising to meet a slowly falling body.
    let enter = hosted_moving(
        floor(PURPLE, Vec2::new(100.0, 300.0)),
        Vec2::new(0.0, -2.0),
        Vec2::new(0.0, -120.0),
    );
    // Exit aperture itself moving along +x at 90 px/s.
    let exit = hosted_moving(
        floor(YELLOW, Vec2::new(500.0, 600.0)),
        Vec2::new(1.5, 0.0),
        Vec2::new(90.0, 0.0),
    );
    // Approach at 180 px/s down: relative approach = 300 px/s into the
    // entry (the aperture rises 120 to meet it). The mapped rest-frame
    // exit speed (300) clears the default floor (220); the exit's own +x
    // motion rides on top.
    let vel_out = match transfer_at(
        Vec2::new(100.0, 301.0),
        Vec2::new(0.0, 180.0),
        enter.clone(),
        exit.clone(),
        &tuning,) {
        Ok(transfer) => transfer.exit_vel,
        other => panic!("expected a transfer, got {other:?}"),
    };
    let exit_normal = Vec2::new(0.0, -1.0);
    let rest_frame_out = (vel_out - exit.vel).dot(exit_normal);
    assert!(
        (rest_frame_out - 300.0).abs() < 1e-3,
        "rest-frame exit speed should be the relative approach speed, got {rest_frame_out}"
    );
    assert!(
        (vel_out.x - exit.vel.x).abs() < 1e-3,
        "the exit aperture's own motion rides on top, got {vel_out:?}"
    );

    // A very slow approach (5 px/s relative) floors to min_exit_speed in the
    // rest frame. The exit's own velocity must not count toward the floor.
    let slow_enter = floor(PURPLE, Vec2::new(100.0, 300.0));
    let vel_out = match transfer_at(
        Vec2::new(100.0, 301.0),
        Vec2::new(0.0, 5.0),
        slow_enter,
        exit.clone(),
        &tuning,) {
        Ok(transfer) => transfer.exit_vel,
        other => panic!("expected a transfer, got {other:?}"),
    };
    let rest_frame_out = (vel_out - exit.vel).dot(exit_normal);
    assert!(
        (rest_frame_out - tuning.min_exit_speed).abs() < 1e-3,
        "rest-frame floor, got {rest_frame_out} (floor {})",
        tuning.min_exit_speed
    );
}


fn wall_portal(channel: PortalChannel, pos: Vec2, normal: Vec2) -> PlacedPortal {
    PlacedPortal::fixed(channel, pos, normal, crate::PORTAL_OPENING_HALF).unwrap()
}



/// A body against the back of a thin host wall must not Begin transit. The
/// capture box reaches through thin material, so Begin checks the front side.
#[test]
fn begin_requires_the_front_side_of_the_plane() {
    // Portal on the left face of a thin wall. The body is 12 px behind the
    // face (inside the capture box) and moves away from it (vel·n < 0).
    let a = wall_portal(PURPLE, Vec2::new(500.0, 450.0), Vec2::new(-1.0, 0.0));
    let b = wall_portal(YELLOW, Vec2::new(100.0, 450.0), Vec2::new(-1.0, 0.0));
    let portals = [a, b];
    let step = transit_step(ambition_platformer2d_core::BodyKinematics { pos: Vec2::new(512.0, 450.0), canonical_size: Vec2::new(4.0, 4.0), vel: // small so it fits + overlaps the thin box
        Vec2::new(80.0, 0.0), ..Default::default() },
        None,
        None,
        &portals,);
    assert!(
        !matches!(step, TransitStep::Begin { .. }),
        "no Begin from behind the plane, got {step:?}"
    );
}

/// The post-crossing cooldown is scoped to the crossed pair: it blocks
/// re-Begin into that pair but leaves a DIFFERENT pair enterable.
#[test]
fn cooldown_is_pair_scoped() {
    use crate::color::PortalChannelColor;
    const TEAL: PortalChannel = PortalChannel::Authored(PortalChannelColor::Teal);
    const RED: PortalChannel = PortalChannel::Authored(PortalChannelColor::Red);
    let portals = [
        floor(PURPLE, Vec2::new(100.0, 300.0)),
        floor(YELLOW, Vec2::new(500.0, 300.0)),
        floor(TEAL, Vec2::new(900.0, 300.0)),
        floor(RED, Vec2::new(1300.0, 300.0)),
    ];
    // Body resting on the TEAL portal, latched against the PURPLE pair.
    let step = transit_step(ambition_platformer2d_core::BodyKinematics { pos: Vec2::new(900.0, 285.0), canonical_size: Vec2::new(24.0, 40.0), vel: Vec2::new(0.0, 40.0), ..Default::default() },
        None,
        Some(PURPLE),
        &portals,);
    assert!(
        matches!(step, TransitStep::Begin { channel, .. } if channel == TEAL),
        "a different pair must stay enterable during the cooldown, got {step:?}"
    );
    // The latched pair itself (either end) is refused.
    let step = transit_step(ambition_platformer2d_core::BodyKinematics { pos: Vec2::new(500.0, 285.0), canonical_size: Vec2::new(24.0, 40.0), vel: Vec2::new(0.0, 40.0), ..Default::default() },
        None,
        Some(PURPLE),
        &portals,);
    assert!(
        matches!(step, TransitStep::Idle),
        "the crossed pair stays latched during the cooldown, got {step:?}"
    );
}



fn ceiling(channel: PortalChannel, pos: Vec2) -> PlacedPortal {
    PlacedPortal::fixed(
        channel,
        pos,
        Vec2::new(0.0, 1.0),
        crate::PORTAL_OPENING_HALF,
    ).unwrap()
}

/// The swept crossing on a floor→ceiling pair that forms an accelerating
/// fall loop with a relaxed fall cap: the overlap tiers are sized for about
/// 63 px per frame (`APPROACH_CARVE_REACH`, `CARVE_DEPTH`); the crossing a
/// motion owner finds in its record takes every cycle, beyond 800 px per
/// frame.
#[test]
fn a_recorded_crossing_takes_the_accelerating_fall_loop_at_any_speed() {
    let floor_y = 300.0;
    let ceiling_y = floor_y - 680.0;
    let portals = [
        floor(PURPLE, Vec2::new(100.0, floor_y)),
        ceiling(YELLOW, Vec2::new(100.0, ceiling_y)),
    ];
    let size = Vec2::new(24.0, 40.0);
    let dt = 1.0 / 30.0;
    let gravity = 4000.0; // px/s², no fall cap — the loop accelerates forever
    let tuning = PortalTuning::default();

    let mut pos = Vec2::new(100.0, ceiling_y + 40.0);
    let mut vel = Vec2::new(0.0, 200.0);
    let mut prev = ae::SweepSample { tick: 0, restriction: Default::default(), turn: None, down: Vec2::ZERO, travel: Default::default(), prev: pos, vel, time: [0.0, 1.0], curr: pos, material: Default::default(), half: Vec2::ZERO };
    let mut transfers = 0u32;
    let mut peak_step = 0.0f32;

    // 140 frames at g=4000 peaks near 630 px per frame. This stays under the
    // one-crossing-per-step bound (the loop is 680 px).
    for frame in 0..140 {
        prev.curr = pos;
        if let Some(transfer) = swept(ambition_platformer2d_core::BodyKinematics { pos: pos, canonical_size: size, vel: vel, ..Default::default() },
            prev, &portals, &tuning) {
            // Out of the exit for the rest of the frame, as its owner goes on.
            let rest = (1.0 - transfer.crossing_time) as f32 * dt;
            vel = transfer.exit_vel;
            pos = transfer.exit_pos + vel * rest;
            transfers += 1;
        }

        // No-embed invariant: the body may be past the floor plane only in
        // the frame it crossed. Still below it here means every tier missed.
        assert!(
            pos.y <= floor_y + 1.0,
            "frame {frame}: body ended {}px past the floor plane at \
             {:.0}px/frame — the transit trigger tunneled",
            pos.y - floor_y,
            vel.y * dt,
        );

        // As in the live system: record post-step pos/vel, then integrate one
        // ballistic frame.
        prev = ae::SweepSample { tick: 0, restriction: Default::default(), turn: None, down: Vec2::ZERO, travel: Default::default(), prev: pos, vel, time: [0.0, 1.0], curr: pos, material: Default::default(), half: Vec2::ZERO };
        vel.y += gravity * dt;
        pos.y += vel.y * dt;
        peak_step = peak_step.max(vel.y * dt);
    }

    assert!(
        peak_step > 500.0,
        "the loop must actually reach tunneling speeds, peaked at {peak_step:.0}px/frame",
    );
    assert!(
        transfers > 40,
        "the loop must keep cycling (one transfer per crossing), got {transfers}",
    );
}

/// Portal M2d: transit moves no root. A record through a mouth, or a stale
/// one that does not end at the body, leaves the straddle machine idle: the
/// body's motion owner takes the crossing in its own step.
#[test]
fn transit_takes_no_crossing_from_a_record() {
    let portals = [
        floor(PURPLE, Vec2::new(100.0, 300.0)),
        floor(YELLOW, Vec2::new(500.0, 300.0)),
    ];
    let body = ae::BodyKinematics { pos: Vec2::new(100.0, 700.0),
        canonical_size: Vec2::new(24.0, 40.0), vel: Vec2::ZERO, ..Default::default() };
    let stale = ae::SweepSample { prev: Vec2::new(100.0, 250.0), curr: Vec2::new(100.0, 350.0),
        ..ae::SweepSample::at_rest(body, Vec2::Y) };
    let through = ae::SweepSample { prev: Vec2::new(100.0, 250.0), curr: body.pos,
        ..ae::SweepSample::at_rest(body, Vec2::Y) };
    assert!(swept(body, through, &portals, &PortalTuning::default()).is_some(), "control: the record crosses");
    for record in [None, Some(stale), Some(through)] {
        let step = transit_step_with_record(body, record, None, None, &portals);
        assert!(matches!(step, TransitStep::Idle), "transit crosses nothing: {step:?}");
    }
}


/// The transit uses the convention in its `PortalTuning`, not a process
/// global. Two sessions in one process can use different conventions, and
/// the order of the calls does not matter.
#[test]
fn two_sessions_in_one_process_keep_their_own_portal_conventions() {
    use crate::tuning::PortalConvention;

    // A pair whose two conventions genuinely disagree — same-facing walls.
    let enter = wall_portal(PURPLE, Vec2::new(500.0, 450.0), Vec2::new(-1.0, 0.0));
    let exit = wall_portal(YELLOW, Vec2::new(900.0, 450.0), Vec2::new(-1.0, 0.0));

    let roll_under = |convention| match transfer_at(
        Vec2::new(495.0, 450.0),
        Vec2::new(-200.0, 0.0),
        PlacedPortal { convention: PortalConvention::map_convention(convention), ..enter.clone() },
        PlacedPortal { convention: PortalConvention::map_convention(convention), ..exit.clone() },
        &PortalTuning::default(),) {
        Ok(transfer) => transfer.map,
        other => panic!("expected a transfer, got {other:?}"),
    };

    // Session A first, then B; then B first, then A. Four calls, two answers.
    let (a_first, b_second) = (
        roll_under(PortalConvention::Reflection),
        roll_under(PortalConvention::Rotation),
    );
    let (b_first, a_second) = (
        roll_under(PortalConvention::Rotation),
        roll_under(PortalConvention::Reflection),
    );
    assert_ne!(
        a_first, b_second,
        "the two conventions agree on this pair, so the fixture cannot show \
         contamination and this test proves nothing"
    );
    assert_eq!(
        (a_first, b_second),
        (a_second, b_first),
        "a session's portal physics changed because ANOTHER session ran first — \
         which is what a process-global convention does"
    );
}

#[test]
fn a_transit_takes_its_convention_from_its_connection() {
    use crate::tuning::PortalConvention;
    let enter = wall_portal(PURPLE, Vec2::new(500.0, 450.0), -Vec2::X);
    let exit = wall_portal(YELLOW, Vec2::new(900.0, 450.0), -Vec2::X);
    let map_under = |convention| match transfer_at(Vec2::new(495.0, 450.0), -Vec2::X * 200.0,
        PlacedPortal { convention: PortalConvention::map_convention(convention), ..enter.clone() },
        PlacedPortal { convention: PortalConvention::map_convention(convention), ..exit.clone() },
        &PortalTuning::default()) {
        Ok(transfer) => transfer.map,
        other => panic!("expected transfer: {other:?}"),
    };
    assert_eq!(map_under(PortalConvention::Reflection).vector(Vec2::Y).unwrap(), Vec2::Y);
    assert_eq!(map_under(PortalConvention::Rotation).vector(Vec2::Y).unwrap(), -Vec2::Y);

}

/// A portal on a slope of 30 degrees (its normal 30 degrees from up, toward
/// the right).
fn on_a_slope(channel: PortalChannel, pos: Vec2) -> PlacedPortal {
    let a = 30.0_f32.to_radians();
    let normal = Vec2::new(a.sin(), -a.cos());
    PlacedPortal::fixed(channel, pos, normal, crate::PORTAL_OPENING_HALF).unwrap()
}

/// The opening of a slanted portal is as long as a level one's, and the
/// capture is turned to its face: a box beside the face's end, inside the
/// box that bounds the face, is not captured.
#[test]
fn a_slanted_portal_opens_as_wide_as_a_level_one_and_captures_on_its_face() {
    let p = on_a_slope(PURPLE, Vec2::new(500.0, 500.0));
    assert!((p.aperture().half_length - floor(PURPLE, Vec2::ZERO).aperture().half_length).abs() < 1.0e-3);
    assert!((p.opening_half_thickness() - crate::types::PORTAL_THICKNESS_HALF).abs() < 1.0e-3);
    let capture = capture_face(&p);
    // On the face, a little in front: captured.
    let t = p.aperture().frame.tangent();
    let on = ae::Aabb::new(p.pos + p.normal * 4.0 + t * 30.0, Vec2::splat(4.0));
    assert!(capture.strict_intersects(on));
    // In the corner of the bounding box, off the face: not.
    let corner = capture.bounds().max - Vec2::splat(3.0);
    assert!(ae::AabbExt::strict_intersects(capture.bounds(), ae::Aabb::new(corner, Vec2::splat(2.0))));
    assert!(!capture.strict_intersects(ae::Aabb::new(corner, Vec2::splat(2.0))));
}

/// A body that walks down into a portal on a slope begins transit at the
/// face and comes out of the partner wall portal when its centre crosses.
#[test]
fn a_body_goes_through_a_portal_on_a_slope() {
    let enter = on_a_slope(PURPLE, Vec2::new(500.0, 500.0));
    let exit = PlacedPortal::fixed(YELLOW, Vec2::new(900.0, 300.0), Vec2::new(-1.0, 0.0), crate::PORTAL_OPENING_HALF).unwrap();
    let portals = vec![enter.clone(), exit.clone()];
    let size = Vec2::new(28.0, 46.0);
    // Standing on the slope over the portal, moving into it.
    let mut center = enter.pos + enter.normal * 26.0;
    let vel = -enter.normal * 200.0;
    let begin = transit_step(ambition_platformer2d_core::BodyKinematics { pos: center, canonical_size: size, vel: vel, ..Default::default() }, None, None, &portals);
    let TransitStep::Begin { channel, .. } = begin else {
        panic!("the body on the slanted face begins transit: {begin:?}");
    };
    assert_eq!(channel, PURPLE);
    let mut step = None;
    for _ in 0..30 {
        let previous = center;
        center += vel / 60.0;
        step = swept(ambition_platformer2d_core::BodyKinematics { pos: center, canonical_size: size, vel: vel, ..Default::default() },
            ae::SweepSample { tick: 0, restriction: Default::default(), turn: None, down: Vec2::ZERO, travel: Default::default(), prev: previous, vel, time: [0.0, 1.0], curr: center, material: Default::default(), half: Vec2::ZERO }, &portals, &PortalTuning::default());
        if step.is_some() {
            break;
        }
    }
    let Some(transfer) = step else {
        panic!("the centre crossed the slanted plane and the body transferred");
    };
    let (pos, out, exit_channel) = (transfer.exit_pos, transfer.exit_vel, transfer.exit_channel);
    assert_eq!(exit_channel, YELLOW);
    assert!((pos - exit.pos).length() < 40.0, "it comes out at the exit ({pos:?})");
    assert!(out.dot(exit.normal) > 0.0, "out of the exit, along its normal ({out:?})");
}

/// A body beside a slanted portal, wider than its opening measured along
/// the slope, does not fit.
#[test]
fn fitting_a_slanted_opening_measures_the_body_along_the_slope() {
    let p = on_a_slope(PURPLE, Vec2::new(0.0, 0.0));
    assert!(portal_fits(Vec2::new(28.0, 46.0), &p));
    assert!(!portal_fits(Vec2::new(80.0, 80.0), &p));
}

/// A portal whose host turns keeps its opening: the same length and
/// thickness at any angle.
#[test]
fn a_portal_that_turns_keeps_its_opening() {
    let mut p = floor(PURPLE, Vec2::ZERO);
    let (along, thick) = (p.aperture().half_length, p.opening_half_thickness());
    for degrees in [10.0_f32, 37.0, 90.0, 135.0, 200.0, 359.0] {
        let a = degrees.to_radians();
        p.turn_to(Vec2::new(a.sin(), -a.cos()));
        assert!((p.aperture().half_length - along).abs() < 1.0e-3, "{degrees}: {}", p.aperture().half_length);
        assert!((p.opening_half_thickness() - thick).abs() < 1.0e-3, "{degrees}: {}", p.opening_half_thickness());
    }
}

#[test]
fn unequal_aperture_transfer_keeps_actual_velocity_samples_and_inverse_map() {
    let enter = PlacedPortal::fixed(PURPLE, Vec2::new(100.0, 100.0), -Vec2::Y, 40.0).unwrap();
    let exit = PlacedPortal::fixed(YELLOW, Vec2::new(500.0, 200.0), Vec2::X, 20.0).unwrap();
    let position = Vec2::new(108.0, 104.0);
    let velocity = Vec2::new(30.0, 1000.0);
    for convention in [ae::frame::MapConvention::Rotation, ae::frame::MapConvention::Reflection] {
        let (enter, exit) = (PlacedPortal { convention, ..enter.clone() }, PlacedPortal { convention, ..exit.clone() });
        let tuning = PortalTuning { min_exit_speed: 0.0, ..Default::default() };
        let forward = PortalTransfer::new(position, velocity, ae::frame::BodyMaterial::IDENTITY, &enter, &exit, &tuning, ae::frame::thread::ClockRate::SHARED).unwrap();
        assert_eq!(forward.map.scale(), 0.5);
        assert_eq!(forward.entry_pos, position);
        assert_eq!(forward.entry_vel, velocity);
        assert_eq!(forward.exit_vel, forward.mapped_vel);
        assert!((forward.exit_vel.length() - velocity.length() * 0.5).abs() < 1.0e-3);
        let inverse = ae::frame::Sim2::through(&exit.aperture(), &enter.aperture(), convention).unwrap();
        assert!((inverse.point(forward.exit_pos).unwrap() - position).length() < 1.0e-4);
        assert!((inverse.vector(forward.mapped_vel).unwrap() - velocity).length() < 1.0e-4);
        assert_eq!(forward.entry_channel, PURPLE);
        assert_eq!(forward.exit_channel, YELLOW);
    }
}

#[test]
fn exit_assistance_does_not_rewrite_the_measured_entry_velocity() {
    let enter = floor(PURPLE, Vec2::ZERO);
    let mut exit = PlacedPortal::fixed(YELLOW, Vec2::new(500.0, 100.0), Vec2::X, crate::PORTAL_OPENING_HALF).unwrap();
    exit.vel = Vec2::new(80.0, 0.0);
    let velocity = Vec2::new(0.0, 5.0);
    let tuning = PortalTuning::default();
    let transfer = PortalTransfer::new(Vec2::ZERO, velocity, ae::frame::BodyMaterial::IDENTITY, &enter, &exit, &tuning, ae::frame::thread::ClockRate::SHARED).unwrap();
    assert_eq!(transfer.entry_vel, velocity);
    assert_eq!(transfer.mapped_vel, Vec2::new(85.0, 0.0));
    assert_eq!(transfer.exit_vel, Vec2::new(80.0 + tuning.min_exit_speed, 0.0));
    assert_eq!(transfer.carried_run(Vec2::X, Vec2::X, 0.0).unwrap(), transfer.exit_vel.x);
}

#[test]
fn an_unrepresentable_transfer_is_a_typed_refusal() {
    let enter = floor(PURPLE, Vec2::ZERO);
    let mut exit = floor(YELLOW, Vec2::new(500.0, 100.0));
    exit.half_length = f32::NAN;
    assert_eq!(transfer_at(Vec2::ZERO, Vec2::Y, enter, exit, &PortalTuning::default()),
        Err(ae::frame::NumericFault::NonFinite));
}


#[test]
fn a_full_turn_takes_a_still_root_at_the_crossing_pose() {
    let mut enter = floor(PURPLE, Vec2::new(100.0, 300.0));
    enter.step = ae::frame::ApertureStep::ending_at(enter.frame(), Vec2::ZERO, std::f32::consts::TAU);
    enter.spin = std::f32::consts::TAU * 60.0;
    let exit = floor(YELLOW, Vec2::new(500.0, 300.0));
    let root = enter.pos + Vec2::new(20.0, -4.0);
    let portals = [enter.clone(), exit.clone()];
    let step = swept(ambition_platformer2d_core::BodyKinematics { pos: root, canonical_size: Vec2::splat(4.0), vel: Vec2::ZERO, ..Default::default() },
        ae::SweepSample { tick: 0, restriction: Default::default(), turn: None, down: Vec2::ZERO, travel: Default::default(), prev: root, vel: Vec2::ZERO, time: [0.0, 1.0], curr: root, material: Default::default(), half: Vec2::ZERO },
        &portals, &PortalTuning::default());
    let Some(transfer) = step else { panic!("the turn takes the still root"); };
    assert!(transfer.crossing_time > 0.0 && transfer.crossing_time < 1.0);
    assert_eq!(transfer.crossing_point, root);
    assert!((root - transfer.enter.frame.origin).dot(transfer.enter.frame.normal).abs() < 1.0e-5);
    assert!(transfer.enter.frame.normal.distance(enter.normal) > 0.5);
    let expected = transfer.map.velocity(&transfer.enter.frame, &transfer.exit.frame, root, Vec2::ZERO).unwrap();
    assert!(transfer.mapped_vel.distance(expected) < 1.0e-4);
    // The crossing maps onto the exit plane; the rest of the tick is the
    // motion owner's, in the exit's chart.
    assert!((transfer.exit_pos - exit.pos).dot(exit.normal).abs() < 1.0e-3, "the crossing maps onto the exit plane");
}


#[test]
fn a_turned_material_box_fits_its_opening_even_when_its_envelope_does_not() {
    let turn = bevy::math::Mat2::from_angle(std::f32::consts::FRAC_PI_4);
    let normal = turn * Vec2::Y;
    let portals = [PlacedPortal::fixed(PURPLE, Vec2::ZERO, normal, 10.0).unwrap(),
        PlacedPortal::fixed(YELLOW, Vec2::new(500.0, 100.0), Vec2::NEG_Y, 10.0).unwrap()];
    for scale in [0.5, 2.0] {
        for reflected in [false, true] {
            let axes = if reflected { turn * bevy::math::Mat2::from_cols(-Vec2::X, Vec2::Y) } else { turn };
            let body = ae::BodyKinematics {
                pos: -normal,
                vel: -normal * 600.0,
                canonical_size: Vec2::new(8.0, 80.0),
                material: ae::frame::BodyMaterial::new(scale, axes).unwrap(),
                ..Default::default()
            };
            assert!(!portal_fits(body.half_extent() * 2.0, &portals[0]),
                "the envelope must be wider than this opening");
            let step = swept(body,
                ae::SweepSample { tick: 0, restriction: Default::default(), turn: None, down: Vec2::ZERO, travel: Default::default(), prev: normal * 100.0,
                    vel: body.vel, time: [0.0, 1.0], curr: body.pos, material: body.material, half: Vec2::ZERO },
                &portals, &PortalTuning::default());
            assert!(step.is_some(),
                "root fit must use canonical material: scale={scale}, reflected={reflected}");
        }
    }
}

/// SR2 (SCALE-FEEL): exit assistance is in the leaving body's units. A body
/// that comes out of a portal too slowly is pushed clear at `min_exit_speed`
/// times the scale it leaves at: its own scale through the pair's map. A
/// still body of scale 2 through an equal pair leaves at twice the canonical
/// speed, a canonical one through a halving pair at half of it, and a body
/// of scale 2 through the halving pair at the canonical speed.
#[test]
fn exit_assistance_is_in_the_leaving_bodys_units() {
    let tuning = PortalTuning::default();
    let material = |scale: f32| ae::frame::BodyMaterial::new(scale, bevy::math::Mat2::IDENTITY).unwrap();
    let enter = PlacedPortal::fixed(PURPLE, Vec2::new(100.0, 100.0), -Vec2::Y, 40.0).unwrap();
    let equal = PlacedPortal::fixed(YELLOW, Vec2::new(500.0, 200.0), Vec2::X, 40.0).unwrap();
    let halving = PlacedPortal::fixed(YELLOW, Vec2::new(500.0, 200.0), Vec2::X, 20.0).unwrap();
    for (scale, exit, leaving) in [(1.0, &equal, 1.0), (2.0, &equal, 2.0), (1.0, &halving, 0.5), (2.0, &halving, 1.0)] {
        let transfer = PortalTransfer::new(Vec2::new(100.0, 100.0), Vec2::ZERO, material(scale), &enter, exit, &tuning, ae::frame::thread::ClockRate::SHARED).unwrap();
        let out = transfer.exit_vel.dot(Vec2::X);
        assert!((out - tuning.min_exit_speed * leaving).abs() < 1.0e-3,
            "scale {scale} leaving at {leaving}: {out} against {}", tuning.min_exit_speed * leaving);
    }
}

