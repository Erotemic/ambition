use super::*;
use crate::world::{SurfaceChain, SurfaceJunction, SurfacePort};

const DT: f32 = 1.0 / 60.0;
const G: Vec2 = Vec2::new(0.0, 1450.0);

fn step_surface_body(
    body: &mut SurfaceBody,
    world: &World,
    params: &MomentumParams,
    frame: MotionFrame,
    inputs: SurfaceInputs,
    dt: f32,
    contacts: Option<&mut Vec<Contact>>,
) {
    super::step_surface_body(body, world, params, frame, inputs, dt, contacts, None);
}

/// The [`MotionFrame`] the environment resolver would supply for acceleration
/// `accel` (call-shape shim for the frame-explicit kernel APIs).
fn gframe(accel: Vec2) -> MotionFrame {
    MotionFrame::from_acceleration(accel).expect("non-zero acceleration")
}

fn frictionless() -> MomentumParams {
    MomentumParams {
        friction: 0.0,
        ..Default::default()
    }
}

fn world_with_chains(chains: Vec<SurfaceChain>) -> World {
    World::new(
        "surface-test",
        Vec2::new(4000.0, 4000.0),
        Vec2::ZERO,
        Vec::new(),
    )
    .with_chains(chains)
}

/// A V-valley: down-slope, flat bottom, up-slope (authored left→right so
/// normals face up).
fn valley() -> SurfaceChain {
    SurfaceChain::open(
        "valley",
        vec![
            Vec2::new(0.0, 0.0),
            Vec2::new(400.0, 300.0),
            Vec2::new(800.0, 300.0),
            Vec2::new(1200.0, 0.0),
        ],
    )
}

/// [`valley`] with its left ramp extended 500px further up the SAME line, so a
/// body braking back up it never reaches the chain's open end. Only the C4
/// symmetry rig needs this; the open-end launch has its own tests.
fn long_valley() -> SurfaceChain {
    SurfaceChain::open(
        "valley-long",
        vec![
            Vec2::new(-400.0, -300.0), // collinear with (0,0)->(400,300)
            Vec2::new(0.0, 0.0),
            Vec2::new(400.0, 300.0),
            Vec2::new(800.0, 300.0),
            Vec2::new(1200.0, 0.0),
        ],
    )
}

/// A 16-gon loop, interior-rideable winding (negative shoelace area),
/// centered at `c` with radius `r`, starting at the bottom point.
fn loop_chain(c: Vec2, r: f32) -> SurfaceChain {
    let n = 16;
    let mut pts = Vec::new();
    for k in 0..n {
        // Start at the bottom; wind so the interior stays on the +normal
        // side (negative shoelace = interior-rideable).
        let ang = std::f32::consts::TAU * (k as f32) / (n as f32);
        let (sin, cos) = ang.sin_cos();
        pts.push(c + Vec2::new(r * sin, r * cos));
    }
    let chain = SurfaceChain::closed_loop("loop", pts);
    assert!(chain.validate().is_empty(), "{:?}", chain.validate());
    assert!(chain.signed_area() < 0.0, "interior-rideable winding");
    chain
}

fn route_switch_chain() -> SurfaceChain {
    // Two topological visits to the same screen-space junction. The first
    // occurrence leads up into the loop proxy; the second leads right onto the
    // runout. The left branch slopes down when traversed in reverse, so vertical
    // steering can distinguish "take the loop" from "take the ramp" in both
    // directions.
    SurfaceChain::open(
        "route-switch",
        vec![
            Vec2::new(-100.0, 50.0),
            Vec2::ZERO,
            Vec2::new(100.0, -50.0),
            Vec2::new(-100.0, -50.0),
            Vec2::ZERO,
            Vec2::new(100.0, 0.0),
        ],
    )
    .with_junctions(vec![SurfaceJunction::new(vec![1, 4])])
}

fn shared_tangent_route_switch_chain() -> SurfaceChain {
    // Both choices leave the switch horizontally for 16px, then diverge. A
    // tangent-only router cannot distinguish them; route lookahead can.
    SurfaceChain::open(
        "shared-tangent-route-switch",
        vec![
            Vec2::new(-100.0, 0.0),
            Vec2::ZERO,
            Vec2::new(16.0, 0.0),
            Vec2::new(100.0, -80.0),
            Vec2::ZERO,
            Vec2::new(16.0, 0.0),
            Vec2::new(100.0, 80.0),
        ],
    )
    .with_junctions(vec![SurfaceJunction::new(vec![1, 4])])
}

fn ride(chain_idx: usize, s: f32, v_t: f32, world: &World, radius: f32) -> SurfaceBody {
    let f = world.chains[chain_idx].frame_at(s);
    let mut b = SurfaceBody::new(f.point + f.normal * radius, radius);
    b.motion = SurfaceMotion::Riding {
        on: SurfaceRef::Chain(chain_idx),
        s,
        v_t,
    };
    b
}

#[test]
fn a_rider_can_enter_a_wall_portal_from_a_floor() {
    use crate::frame::{PortalAperture, PortalFrame, thread::{PieceBudget, PortalLink}};

    let entry = PortalAperture { frame: PortalFrame::fixed(Vec2::new(200.0, 76.0), -Vec2::X), half_length: 64.0 };
    let exit = PortalAperture { frame: PortalFrame::fixed(Vec2::new(500.0, 76.0), Vec2::X), half_length: 64.0 };
    let links = [PortalLink::new(entry, exit, 0, crate::frame::MapConvention::Reflection), PortalLink::new(exit, entry, 1, crate::frame::MapConvention::Reflection)];
    let portals = MotionAdmission { span: Default::default(), links: &links, first: None,
        budget: PieceBudget::COMPOSED};
    let world = World::new("wall portal", Vec2::splat(1000.0), Vec2::ZERO, vec![
        crate::Block::solid("entry wall", Vec2::new(200.0, 12.0), Vec2::new(48.0, 128.0)),
        crate::Block::solid("exit wall", Vec2::new(452.0, 12.0), Vec2::new(48.0, 128.0)),
    ]).with_chains(vec![SurfaceChain::open("road", vec![Vec2::new(0.0, 100.0), Vec2::new(1000.0, 100.0)])]);
    for (admission, crosses) in [(None, false), (Some(portals), true)] {
        let mut body = ride(0, 170.0, 1000.0, &world, 24.0);
        for _ in 0..3 {
            super::step_surface_body(&mut body, &world, &frictionless(), gframe(G),
                SurfaceInputs::default(), DT, None, admission);
        }
        assert_eq!(body.pos.x > entry.frame.origin.x, crosses, "{body:?}");
    }
}

#[test]
fn a_rider_loses_support_at_an_open_floor_portal_without_a_jump() {
    use crate::frame::{PortalAperture, PortalFrame, thread::{PieceBudget, PortalLink}};

    let entry = PortalAperture { frame: PortalFrame::fixed(Vec2::new(400.0, 100.0), -Vec2::Y), half_length: 64.0 };
    let exit = PortalAperture { frame: PortalFrame::fixed(Vec2::new(800.0, 76.0), Vec2::X), half_length: 64.0 };
    let links = [PortalLink::new(entry, exit, 0, crate::frame::MapConvention::Reflection), PortalLink::new(exit, entry, 1, crate::frame::MapConvention::Reflection)];
    let portals = MotionAdmission { span: Default::default(), links: &links, first: None,
        budget: PieceBudget::COMPOSED};
    let floor = SurfaceChain::open("road", vec![Vec2::new(0.0, 100.0), Vec2::new(700.0, 100.0)]);
    let world = World::new("floor portal", Vec2::splat(1000.0), Vec2::ZERO, vec![
        crate::Block::solid("floor", Vec2::new(0.0, 100.0), Vec2::new(700.0, 80.0)),
        crate::Block::solid("exit wall", Vec2::new(752.0, 12.0), Vec2::new(48.0, 128.0)),
    ]).with_chains(vec![floor]);
    for (admission, crosses) in [(None, false), (Some(portals), true)] {
        let mut body = ride(0, 300.0, 200.0, &world, 24.0);
        for _ in 0..50 {
            super::step_surface_body(&mut body, &world, &frictionless(), gframe(G),
                SurfaceInputs::default(), DT, None, admission);
            if body.pos.y > entry.frame.origin.y {
                break;
            }
        }
        assert_eq!(body.pos.y > entry.frame.origin.y, crosses, "{body:?}");
    }
}

#[test]
fn slope_accelerates_downhill_and_energy_never_grows() {
    let world = world_with_chains(vec![valley()]);
    // Start at rest near the top of the left slope.
    let mut body = ride(0, 10.0, 0.0, &world, 14.0);
    let start_height = -body.pos.y; // y-down: height = -y
    let params = frictionless();
    let mut max_speed: f32 = 0.0;
    let mut max_height_after_start = f32::MIN;
    let mut left_start = false;
    for _ in 0..600 {
        step_surface_body(
            &mut body,
            &world,
            &params,
            MotionFrame::from_acceleration(G).expect("non-zero acceleration"),
            SurfaceInputs::default(),
            DT,
            None,
        );
        max_speed = max_speed.max(body.vel.length());
        if let SurfaceMotion::Riding { s, .. } = body.motion {
            if s > 100.0 {
                left_start = true;
            }
            if left_start {
                max_height_after_start = max_height_after_start.max(-body.pos.y);
            }
        }
    }
    assert!(left_start, "gravity pulled the body down the slope");
    assert!(max_speed > 500.0, "gained real speed downhill: {max_speed}");
    // Energy sanity: it never climbs ABOVE its start height (small
    // integration slack allowed).
    assert!(
        max_height_after_start <= start_height + 2.0,
        "energy grew: start height {start_height}, reached {max_height_after_start}"
    );
}

#[test]
fn uphill_decelerates_and_the_body_oscillates_in_the_valley() {
    let world = world_with_chains(vec![valley()]);
    let mut body = ride(0, 10.0, 0.0, &world, 14.0);
    let params = frictionless();
    // Track the sign of v_t: it must flip at least twice (down, up the
    // far slope, back down) within a few seconds.
    let mut flips = 0;
    let mut last_sign = 0.0f32;
    for _ in 0..900 {
        step_surface_body(
            &mut body,
            &world,
            &params,
            MotionFrame::from_acceleration(G).expect("non-zero acceleration"),
            SurfaceInputs::default(),
            DT,
            None,
        );
        if let SurfaceMotion::Riding { v_t, .. } = body.motion {
            let sign = if v_t > 10.0 {
                1.0
            } else if v_t < -10.0 {
                -1.0
            } else {
                last_sign
            };
            if last_sign != 0.0 && sign != last_sign {
                flips += 1;
            }
            last_sign = sign;
        }
    }
    assert!(flips >= 2, "valley oscillation (got {flips} turn flips)");
}

#[test]
fn input_cannot_exceed_top_speed_but_slopes_can() {
    let flat = SurfaceChain::open(
        "flat",
        vec![Vec2::new(0.0, 300.0), Vec2::new(20000.0, 300.0)],
    );
    let world = world_with_chains(vec![flat]);
    let mut body = ride(0, 10.0, 0.0, &world, 14.0);
    let params = frictionless();
    for _ in 0..600 {
        step_surface_body(
            &mut body,
            &world,
            &params,
            MotionFrame::from_acceleration(G).expect("non-zero acceleration"),
            SurfaceInputs {
                local_axes: crate::LocalAxes::new(1.0, 0.0),
                ..Default::default()
            },
            DT,
            None,
        );
    }
    let SurfaceMotion::Riding { v_t, .. } = body.motion else {
        panic!("still riding the flat");
    };
    assert!(
        (v_t - params.top_speed).abs() < 20.0,
        "input holds top speed: {v_t}"
    );
    // A steep downhill exceeds it.
    let world2 = world_with_chains(vec![valley()]);
    let mut fast = ride(0, 10.0, params.top_speed, &world2, 14.0);
    for _ in 0..25 {
        step_surface_body(
            &mut fast,
            &world2,
            &params,
            MotionFrame::from_acceleration(G).expect("non-zero acceleration"),
            SurfaceInputs {
                local_axes: crate::LocalAxes::new(1.0, 0.0),
                ..Default::default()
            },
            DT,
            None,
        );
    }
    if let SurfaceMotion::Riding { v_t, .. } = fast.motion {
        assert!(v_t > params.top_speed + 50.0, "slope exceeds cap: {v_t}");
    }
}

#[test]
fn loop_completes_above_threshold_speed_and_sheds_below() {
    let world = world_with_chains(vec![loop_chain(Vec2::new(500.0, 300.0), 150.0)]);
    let params = frictionless();
    // FAST: launch around the loop from the bottom.
    let mut fast = ride(0, 1.0, 1400.0, &world, 14.0);
    let mut reached_top = false;
    let mut always_riding = true;
    for _ in 0..240 {
        step_surface_body(
            &mut fast,
            &world,
            &params,
            MotionFrame::from_acceleration(G).expect("non-zero acceleration"),
            SurfaceInputs::default(),
            DT,
            None,
        );
        match fast.motion {
            SurfaceMotion::Riding { .. } => {
                // Top of the loop = body above the center.
                if fast.pos.y < 300.0 - 100.0 {
                    reached_top = true;
                }
            }
            SurfaceMotion::Airborne => always_riding = false,
        }
        if reached_top && matches!(fast.motion, SurfaceMotion::Riding { .. }) {
            break;
        }
    }
    assert!(
        reached_top && always_riding,
        "fast body rides through the loop top (reached_top={reached_top}, always_riding={always_riding})"
    );
    // SLOW: cannot complete the loop — it either sheds off the wall or
    // oscillates in the bowl (halfpipe-style); it must never reach the top.
    let mut slow = ride(0, 1.0, 600.0, &world, 14.0);
    let mut slow_reached_top = false;
    for _ in 0..240 {
        step_surface_body(
            &mut slow,
            &world,
            &params,
            MotionFrame::from_acceleration(G).expect("non-zero acceleration"),
            SurfaceInputs::default(),
            DT,
            None,
        );
        if matches!(slow.motion, SurfaceMotion::Riding { .. }) && slow.pos.y < 300.0 - 100.0 {
            slow_reached_top = true;
        }
    }
    assert!(!slow_reached_top, "slow body must not complete the loop");
}

#[test]
fn open_ramp_end_launches_with_the_end_tangent() {
    let ramp = SurfaceChain::open(
        "launch-ramp",
        vec![
            Vec2::new(0.0, 300.0),
            Vec2::new(300.0, 300.0),
            Vec2::new(500.0, 200.0),
        ],
    );
    let world = world_with_chains(vec![ramp]);
    let params = frictionless();
    let mut body = ride(0, 10.0, 800.0, &world, 14.0);
    let mut launched_vel = None;
    for _ in 0..120 {
        step_surface_body(
            &mut body,
            &world,
            &params,
            MotionFrame::from_acceleration(G).expect("non-zero acceleration"),
            SurfaceInputs::default(),
            DT,
            None,
        );
        if matches!(body.motion, SurfaceMotion::Airborne) {
            launched_vel = Some(body.vel);
            break;
        }
    }
    let v = launched_vel.expect("ran off the ramp end");
    // The end tangent points up-and-right: (200,-100)/|.| — the launch
    // velocity must be along it (within a step of gravity).
    let t = (Vec2::new(500.0, 200.0) - Vec2::new(300.0, 300.0)).normalize();
    let along = v.normalize().dot(t);
    assert!(
        along > 0.98,
        "launched along the ramp tangent: {v:?} vs {t:?}"
    );
}

#[test]
fn convex_crest_launches_at_speed_and_follows_at_a_walk() {
    // A flat run into a gentle downhill: convex joint.
    let crest = SurfaceChain::open(
        "crest",
        vec![
            Vec2::new(0.0, 300.0),
            Vec2::new(400.0, 300.0),
            Vec2::new(800.0, 500.0),
            Vec2::new(1600.0, 900.0),
        ],
    );
    let world = world_with_chains(vec![crest]);
    let params = frictionless();
    // FAST over the crest: leaves the ground.
    let mut fast = ride(0, 10.0, 1200.0, &world, 14.0);
    let mut went_airborne = false;
    for _ in 0..60 {
        step_surface_body(
            &mut fast,
            &world,
            &params,
            MotionFrame::from_acceleration(G).expect("non-zero acceleration"),
            SurfaceInputs::default(),
            DT,
            None,
        );
        if matches!(fast.motion, SurfaceMotion::Airborne) {
            went_airborne = true;
            break;
        }
    }
    assert!(went_airborne, "fast body launches off the crest");
    // Slow walk: follows the surface over the joint.
    let mut slow = ride(0, 380.0, 120.0, &world, 14.0);
    let mut crossed_riding = false;
    for _ in 0..120 {
        step_surface_body(
            &mut slow,
            &world,
            &params,
            MotionFrame::from_acceleration(G).expect("non-zero acceleration"),
            SurfaceInputs {
                local_axes: crate::LocalAxes::new(1.0, 0.0),
                ..Default::default()
            },
            DT,
            None,
        );
        if let SurfaceMotion::Riding { s, .. } = slow.motion {
            if s > 450.0 {
                crossed_riding = true;
                break;
            }
        } else {
            break;
        }
    }
    assert!(crossed_riding, "slow body follows the crest joint");
}

#[test]
fn airborne_body_lands_on_a_chain_and_starts_riding() {
    let floor = SurfaceChain::open(
        "floor",
        vec![Vec2::new(0.0, 400.0), Vec2::new(1000.0, 400.0)],
    );
    let world = world_with_chains(vec![floor]);
    let params = MomentumParams::default();
    let mut body = SurfaceBody::new(Vec2::new(500.0, 200.0), 14.0);
    let mut contacts = Vec::new();
    for _ in 0..240 {
        step_surface_body(
            &mut body,
            &world,
            &params,
            MotionFrame::from_acceleration(G).expect("non-zero acceleration"),
            SurfaceInputs::default(),
            DT,
            Some(&mut contacts),
        );
        if body.riding() {
            break;
        }
    }
    assert!(body.riding(), "fell onto the chain and stuck");
    // Snapped to the surface: center = point + normal*radius.
    assert!(
        (body.pos.y - (400.0 - 14.0)).abs() < 0.5,
        "pos {:?}",
        body.pos
    );
    // The landing contact is a Chain source with an up normal.
    assert!(contacts
        .iter()
        .any(|c| matches!(c.source, ContactSource::Chain { .. })
            && (c.normal - Vec2::new(0.0, -1.0)).length() < 1e-3));
}

#[test]
fn chains_are_one_sided_a_body_passes_from_behind() {
    let floor = SurfaceChain::open(
        "floor",
        vec![Vec2::new(0.0, 400.0), Vec2::new(1000.0, 400.0)],
    );
    let world = world_with_chains(vec![floor]);
    let params = MomentumParams::default();
    // Below the floor moving up: approaches from the solid side.
    let mut body = SurfaceBody::new(Vec2::new(500.0, 500.0), 14.0);
    body.vel = Vec2::new(0.0, -900.0);
    for _ in 0..30 {
        step_surface_body(
            &mut body,
            &world,
            &params,
            MotionFrame::from_acceleration(G).expect("non-zero acceleration"),
            SurfaceInputs::default(),
            DT,
            None,
        );
    }
    assert!(
        !body.riding() && body.pos.y < 400.0,
        "passed through from the back side: {:?}",
        body.pos
    );
}

#[test]
fn airborne_body_sweeps_into_solid_blocks_no_tunneling() {
    let mut world = world_with_chains(vec![]);
    world.blocks.push(crate::world::Block::solid(
        "wall",
        Vec2::new(600.0, 0.0),
        Vec2::new(50.0, 1000.0),
    ));
    let params = MomentumParams::default();
    let mut body = SurfaceBody::new(Vec2::new(100.0, 500.0), 14.0);
    body.vel = Vec2::new(30000.0, 0.0); // 500px per frame: must not tunnel
    let mut contacts = Vec::new();
    step_surface_body(
        &mut body,
        &world,
        &params,
        MotionFrame::from_acceleration(G).expect("non-zero acceleration"),
        SurfaceInputs::default(),
        DT,
        Some(&mut contacts),
    );
    assert!(
        body.pos.x <= 600.0 - 14.0 + 0.5,
        "stopped at the wall face: {:?}",
        body.pos
    );
    assert!(body.vel.x.abs() < 1.0, "into-wall velocity killed");
    assert!(contacts
        .iter()
        .any(|c| (c.normal - Vec2::new(-1.0, 0.0)).length() < 1e-3));
}

#[test]
fn jump_leaves_along_the_surface_normal_with_tangent_momentum() {
    let floor = SurfaceChain::open(
        "floor",
        vec![Vec2::new(0.0, 400.0), Vec2::new(2000.0, 400.0)],
    );
    let world = world_with_chains(vec![floor]);
    let params = MomentumParams::default();
    let mut body = ride(0, 500.0, 600.0, &world, 14.0);
    step_surface_body(
        &mut body,
        &world,
        &params,
        MotionFrame::from_acceleration(G).expect("non-zero acceleration"),
        SurfaceInputs {
            local_axes: crate::LocalAxes::ZERO,
            jump_pressed: true,
        },
        DT,
        None,
    );
    assert!(!body.riding());
    assert!(body.vel.x > 550.0, "kept tangent momentum: {:?}", body.vel);
    assert!(
        body.vel.y < -500.0,
        "launched along +normal (up): {:?}",
        body.vel
    );
}

/// THE C4 rig: the whole scenario rotated 90° (points and gravity) must
/// produce the SAME trajectory rotated 90°. The follower is pure vector
/// math — no cardinal-axis assumptions — so this holds tightly.
#[test]
fn c4_rotation_symmetry_the_rotated_valley_matches() {
    // Exact 90° rotation in f32: (x, y) -> (y, -x) (plus a translation to
    // keep coordinates positive; translations are exact for these values).
    let rot = |p: Vec2| Vec2::new(p.y, -p.x) + Vec2::new(0.0, 2000.0);
    let rot_v = |p: Vec2| Vec2::new(p.y, -p.x);

    // The valley with 500px of extra runway PREPENDED along the same line as its left ramp —
    // geometrically identical where the body travels, and `ride(.., 510.0, ..)` starts it at
    // the exact world point `s = 10` named on the bare `valley()`. A symmetry test must not
    // straddle a discrete knife edge: the two rotated runs would disagree by a whole frame of
    // state, which says nothing about symmetry.
    let chain_a = long_valley();
    let chain_b = SurfaceChain::open(
        "valley-rot",
        chain_a.points.iter().map(|&p| rot(p)).collect(),
    );
    let world_a = world_with_chains(vec![chain_a]);
    let world_b = world_with_chains(vec![chain_b]);
    let params = frictionless();
    let g_a = G;
    let g_b = rot_v(G);

    let mut a = ride(0, 510.0, 0.0, &world_a, 14.0);
    let mut b = ride(0, 510.0, 0.0, &world_b, 14.0);
    for frame in 0..600 {
        let run = if frame < 120 {
            1.0
        } else if frame < 300 {
            0.0
        } else {
            -1.0
        };
        let input = SurfaceInputs {
            // Scripted local input: run right for 2s, coast, then brake.
            local_axes: crate::LocalAxes::new(run, 0.0),
            jump_pressed: frame == 360,
        };
        step_surface_body(
            &mut a,
            &world_a,
            &params,
            MotionFrame::from_acceleration(g_a).expect("non-zero acceleration"),
            input,
            DT,
            None,
        );
        step_surface_body(
            &mut b,
            &world_b,
            &params,
            MotionFrame::from_acceleration(g_b).expect("non-zero acceleration"),
            input,
            DT,
            None,
        );
        let mapped = rot(a.pos);
        // Sub-pixel agreement: the translation in `rot` shifts f32
        // rounding between the two runs, so exact bit-equality is not
        // available — but half a pixel over 10 seconds of riding, joint
        // crossings, launches, and ballistic fall IS the symmetry.
        assert!(
            (mapped - b.pos).length() < 0.5,
            "frame {frame}: rotated trajectory diverged: {:?} vs {:?} (orig {:?})",
            mapped,
            b.pos,
            a.pos
        );
        assert_eq!(a.riding(), b.riding(), "frame {frame}: state diverged");
    }
}

// ---- blocks are surfaces (the Sanic-in-a-normal-room fix) ----

fn world_with_blocks(blocks: Vec<crate::world::Block>) -> World {
    World::new("block-test", Vec2::new(4000.0, 4000.0), Vec2::ZERO, blocks)
}

fn floor_block(min: Vec2, size: Vec2) -> crate::world::Block {
    crate::world::Block::solid("floor", min, size)
}

#[test]
fn body_lands_runs_and_jumps_on_a_block_floor() {
    // A plain solid floor — no authored chains anywhere. The momentum
    // body must land (ride), accelerate under input, and jump: the exact
    // capabilities that were chain-only before blocks became surfaces.
    let world = world_with_blocks(vec![floor_block(
        Vec2::new(0.0, 500.0),
        Vec2::new(2000.0, 100.0),
    )]);
    let params = frictionless();
    let mut body = SurfaceBody::new(Vec2::new(200.0, 400.0), 14.0);

    // Fall on: within a second it must be riding the block's top face.
    for _ in 0..60 {
        step_surface_body(
            &mut body,
            &world,
            &params,
            MotionFrame::from_acceleration(G).expect("non-zero acceleration"),
            SurfaceInputs::default(),
            DT,
            None,
        );
    }
    assert!(body.riding(), "body never grounded on the block floor");
    assert!(
        matches!(
            body.motion,
            SurfaceMotion::Riding {
                on: SurfaceRef::Block(0),
                ..
            }
        ),
        "riding the block, not a phantom chain: {:?}",
        body.motion
    );
    assert!(
        (body.pos.y - (500.0 - 14.0)).abs() < 1.0,
        "resting on the top face"
    );

    // Run right: real horizontal progress (the old slide-only block path
    // dropped the frame remainder at toi≈0 — near-zero advance).
    let x0 = body.pos.x;
    for _ in 0..60 {
        let input = SurfaceInputs {
            local_axes: crate::LocalAxes::new(1.0, 0.0),
            jump_pressed: false,
        };
        step_surface_body(
            &mut body,
            &world,
            &params,
            MotionFrame::from_acceleration(G).expect("non-zero acceleration"),
            input,
            DT,
            None,
        );
    }
    assert!(body.riding(), "still grounded while running");
    assert!(
        body.pos.x - x0 > 200.0,
        "ran along the floor: {} -> {}",
        x0,
        body.pos.x
    );

    // Jump: leaves the surface along the normal, moving up.
    let input = SurfaceInputs {
        local_axes: crate::LocalAxes::ZERO,
        jump_pressed: true,
    };
    step_surface_body(
        &mut body,
        &world,
        &params,
        MotionFrame::from_acceleration(G).expect("non-zero acceleration"),
        input,
        DT,
        None,
    );
    assert!(!body.riding(), "jump detaches");
    assert!(
        body.vel.y < -200.0,
        "jump launches against gravity: {:?}",
        body.vel
    );
}

#[test]
fn flush_block_seams_do_not_stop_a_runner() {
    // Two flush blocks forming one continuous floor. Crossing the seam
    // costs at most a micro-launch + same-frame reattach; speed carries.
    let world = world_with_blocks(vec![
        floor_block(Vec2::new(0.0, 500.0), Vec2::new(400.0, 100.0)),
        floor_block(Vec2::new(400.0, 500.0), Vec2::new(2000.0, 100.0)),
    ]);
    let params = frictionless();
    let mut body = SurfaceBody::new(Vec2::new(100.0, 470.0), 14.0);
    for _ in 0..30 {
        step_surface_body(
            &mut body,
            &world,
            &params,
            MotionFrame::from_acceleration(G).expect("non-zero acceleration"),
            SurfaceInputs::default(),
            DT,
            None,
        );
    }
    assert!(body.riding(), "grounded on the first block");
    for _ in 0..150 {
        let input = SurfaceInputs {
            local_axes: crate::LocalAxes::new(1.0, 0.0),
            jump_pressed: false,
        };
        step_surface_body(
            &mut body,
            &world,
            &params,
            MotionFrame::from_acceleration(G).expect("non-zero acceleration"),
            input,
            DT,
            None,
        );
    }
    assert!(body.pos.x > 500.0, "crossed the seam: {:?}", body.pos);
    assert!(
        matches!(
            body.motion,
            SurfaceMotion::Riding {
                on: SurfaceRef::Block(1),
                ..
            }
        ),
        "riding the second block: {:?}",
        body.motion
    );
    assert!(
        (body.pos.y - (500.0 - 14.0)).abs() < 2.0,
        "still on the floor plane"
    );
}

/// A broken monitor leaves the list of blocks, and each block after it moves
/// down one place. The rider stays on its own block, and falls when that goes.
#[test]
fn a_rider_stays_on_its_block_when_an_earlier_block_goes() {
    let mut world = world_with_blocks(vec![
        floor_block(Vec2::new(900.0, 0.0), Vec2::new(32.0, 32.0)),
        floor_block(Vec2::new(4000.0, 500.0), Vec2::new(400.0, 100.0)),
        floor_block(Vec2::new(0.0, 500.0), Vec2::new(400.0, 100.0)),
    ]);
    let mut body = SurfaceBody::new(Vec2::new(4200.0, 470.0), 14.0);
    let mut step = |world: &World, body: &mut SurfaceBody| step_surface_body(body, world, &frictionless(),
        MotionFrame::from_acceleration(G).expect("non-zero acceleration"), SurfaceInputs::default(), DT, None);
    for _ in 0..30 {
        step(&world, &mut body);
    }
    assert!(matches!(body.motion, SurfaceMotion::Riding { on: SurfaceRef::Block(1), .. }), "{:?}", body.motion);
    let before = body.pos;

    world.blocks.hide(0);
    step(&world, &mut body);
    assert!(matches!(body.motion, SurfaceMotion::Riding { on: SurfaceRef::Block(0), .. }), "{:?}", body.motion);
    assert!(body.pos.distance(before) < 1.0, "from {before:?} to {:?}", body.pos);

    world.blocks.hide(0);
    step(&world, &mut body);
    assert!(!body.riding() && body.pos.distance(before) < 1.0, "its block is gone: {body:?}");
}

#[test]
fn walking_off_a_block_edge_launches_and_never_wraps() {
    // A block corner is a convex joint whose wall face carries no
    // pressing load — walking off the edge must LAUNCH (fall), never
    // wrap around onto the wall.
    let world = world_with_blocks(vec![floor_block(
        Vec2::new(0.0, 500.0),
        Vec2::new(400.0, 100.0),
    )]);
    let params = frictionless();
    let mut body = SurfaceBody::new(Vec2::new(300.0, 470.0), 14.0);
    for _ in 0..30 {
        step_surface_body(
            &mut body,
            &world,
            &params,
            MotionFrame::from_acceleration(G).expect("non-zero acceleration"),
            SurfaceInputs::default(),
            DT,
            None,
        );
    }
    assert!(body.riding());
    let mut went_airborne = false;
    for _ in 0..120 {
        let input = SurfaceInputs {
            local_axes: crate::LocalAxes::new(1.0, 0.0),
            jump_pressed: false,
        };
        step_surface_body(
            &mut body,
            &world,
            &params,
            MotionFrame::from_acceleration(G).expect("non-zero acceleration"),
            input,
            DT,
            None,
        );
        if !body.riding() {
            went_airborne = true;
        }
        if body.riding() {
            // Any riding position must stay on the TOP face — never the
            // right wall (x would pin to 400+radius) or the underside.
            assert!(
                body.pos.y <= 500.0 - 14.0 + 1.0,
                "wrapped off the top face: {:?}",
                body.pos
            );
        }
    }
    assert!(went_airborne, "never launched off the edge");
    assert!(body.pos.x > 400.0, "carried past the edge: {:?}", body.pos);
}

#[test]
fn ceiling_bonk_deflects_and_never_sticks() {
    // Jumping up into a block's underside: landing is load-bearing
    // (press <= 0 on the bottom face), so the body deflects and falls —
    // it never glues to a corridor roof.
    let world = world_with_blocks(vec![floor_block(
        Vec2::new(0.0, 0.0),
        Vec2::new(2000.0, 100.0),
    )]);
    let params = frictionless();
    let mut body = SurfaceBody::new(Vec2::new(500.0, 300.0), 14.0);
    body.vel = Vec2::new(300.0, -900.0); // fast up + sideways
    for _ in 0..120 {
        step_surface_body(
            &mut body,
            &world,
            &params,
            MotionFrame::from_acceleration(G).expect("non-zero acceleration"),
            SurfaceInputs::default(),
            DT,
            None,
        );
        assert!(!body.riding(), "stuck to the ceiling: {:?}", body.motion);
    }
    assert!(body.vel.y > 0.0, "falling again after the bonk");
}

#[test]
fn rotated_gravity_lands_on_the_gravity_side_face_of_a_block() {
    // C4 discipline: with gravity pointing +x, a block's LEFT face is
    // "the floor" (press > 0) and the body lands and rides it.
    let world = world_with_blocks(vec![floor_block(
        Vec2::new(1000.0, 0.0),
        Vec2::new(200.0, 2000.0),
    )]);
    let params = frictionless();
    let g = Vec2::new(1450.0, 0.0);
    let mut body = SurfaceBody::new(Vec2::new(800.0, 900.0), 14.0);
    for _ in 0..90 {
        step_surface_body(
            &mut body,
            &world,
            &params,
            MotionFrame::from_acceleration(g).expect("non-zero acceleration"),
            SurfaceInputs::default(),
            DT,
            None,
        );
    }
    assert!(body.riding(), "grounded on the gravity-side face");
    assert!(
        (body.pos.x - (1000.0 - 14.0)).abs() < 1.0,
        "resting on the left face: {:?}",
        body.pos
    );
    // "Run" along the wall-floor: tangent motion works in the rotated frame.
    let y0 = body.pos.y;
    for _ in 0..60 {
        let input = SurfaceInputs {
            local_axes: crate::LocalAxes::new(1.0, 0.0),
            jump_pressed: false,
        };
        step_surface_body(
            &mut body,
            &world,
            &params,
            MotionFrame::from_acceleration(g).expect("non-zero acceleration"),
            input,
            DT,
            None,
        );
    }
    assert!(body.riding());
    assert!(
        (body.pos.y - y0).abs() > 100.0,
        "ran along the face: {} -> {}",
        y0,
        body.pos.y
    );
}

/// Air control must push the way the stick points. `tangent_of` is the ONE
/// handedness definition in the engine: the along-surface axis of a FLOOR is
/// `tangent_of(floor_normal)`, and a floor's normal is `-gravity`. The airborne
/// branch built its side axis from `tangent_of(gravity)` instead — the exact
/// negation — so holding right in mid-air accelerated a momentum body LEFT.
///
/// Nothing caught it because no test held a direction in the air: every
/// airborne test here is ballistic or a landing. Sanic's ball dash is what
/// finally read the airborne side axis (demos/sanic.md), and it read it wrong
/// on purpose, to match the kernel — which is how the kernel got audited.
#[test]
fn airborne_air_control_pushes_toward_the_held_direction() {
    let world = world_with_chains(vec![]);
    let params = MomentumParams::default();
    let gravity = Vec2::new(0.0, 900.0); // +y is down

    for (run, expect_sign) in [(1.0_f32, 1.0_f32), (-1.0, -1.0)] {
        let mut body = SurfaceBody::new(Vec2::new(0.0, 0.0), 14.0);
        for _ in 0..30 {
            step_surface_body(
                &mut body,
                &world,
                &params,
                MotionFrame::from_acceleration(gravity).expect("non-zero acceleration"),
                SurfaceInputs {
                    local_axes: crate::LocalAxes::new(run, 0.0),
                    jump_pressed: false,
                },
                1.0 / 60.0,
                None,
            );
        }
        assert!(
            body.vel.x * expect_sign > 0.0,
            "held run={run}, drifted vel.x={} — air control is mirrored",
            body.vel.x
        );
    }
}

/// The same statement, frame-agnostically: under rotated gravity the side axis
/// is still `tangent_of(-gravity)`, so `run` means "toward the body's own
/// local right", never "toward screen +x".
#[test]
fn airborne_air_control_is_gravity_relative() {
    let world = world_with_chains(vec![]);
    let params = MomentumParams::default();
    // Gravity points LEFT: local "down" is -x, so local "right" is -y (up-screen).
    let gravity = Vec2::new(-900.0, 0.0);
    let expected_side = crate::frame::tangent_of(-gravity.normalize());

    let mut body = SurfaceBody::new(Vec2::ZERO, 14.0);
    for _ in 0..30 {
        step_surface_body(
            &mut body,
            &world,
            &params,
            MotionFrame::from_acceleration(gravity).expect("non-zero acceleration"),
            SurfaceInputs {
                local_axes: crate::LocalAxes::new(1.0, 0.0),
                jump_pressed: false,
            },
            1.0 / 60.0,
            None,
        );
    }
    assert!(
        body.vel.dot(expected_side) > 0.0,
        "vel={:?} should have a positive component along the local side axis {expected_side:?}",
        body.vel
    );
}

/// A body that runs off the end of a flat chain must FALL, not hover.
///
/// The launch places it exactly at the end vertex, one radius above the surface, moving
/// horizontally. `project` clamps arc length to the chain, so the next airborne sweep
/// re-attached it at that same vertex, from which the ride step launched it again — a two-frame
/// limit cycle with the position frozen at the lip. Two bugs holding each other up.
#[test]
fn running_off_a_flat_chains_end_falls_instead_of_hovering_at_the_lip() {
    let floor = SurfaceChain::open(
        "floor",
        vec![Vec2::new(0.0, 600.0), Vec2::new(1500.0, 600.0)],
    );
    let world = world_with_chains(vec![floor]);
    let params = MomentumParams::default();
    // Riding at the top speed the params allow, one tick from the end.
    let mut body = ride(0, 1480.0, params.top_speed, &world, 15.0);

    let mut left_the_chain_at = None;
    for frame in 0..240 {
        step_surface_body(
            &mut body,
            &world,
            &params,
            MotionFrame::from_acceleration(Vec2::new(0.0, 1450.0)).expect("non-zero acceleration"),
            SurfaceInputs {
                local_axes: crate::LocalAxes::new(1.0, 0.0),
                jump_pressed: false,
            },
            DT,
            None,
        );
        if !body.riding() && left_the_chain_at.is_none() {
            left_the_chain_at = Some(frame);
        }
    }
    let launched = left_the_chain_at.expect("must leave the chain");
    assert!(launched < 10, "left the chain at frame {launched}");
    assert!(!body.riding(), "and it never re-attaches to the lip");
    assert!(
        body.pos.x > 1500.0,
        "it carried its momentum past the end: x={}",
        body.pos.x
    );
    assert!(
        body.pos.y > 600.0,
        "and gravity took it BELOW the floor plane rather than pinning it at \
         the lip: y={}",
        body.pos.y
    );
}

/// The guard is one-directional: a body landing on a chain's last vertex while
/// moving back ONTO the chain still attaches. Otherwise every ramp tip would
/// become un-standable.
#[test]
fn landing_on_the_tip_of_a_ramp_while_moving_inward_still_attaches() {
    let floor = SurfaceChain::open(
        "floor",
        vec![Vec2::new(0.0, 600.0), Vec2::new(1500.0, 600.0)],
    );
    let world = world_with_chains(vec![floor]);
    let params = MomentumParams::default();
    // Falling onto the very end of the chain, drifting LEFT (back onto it).
    let mut body = SurfaceBody::new(Vec2::new(1499.0, 560.0), 15.0);
    body.vel = Vec2::new(-50.0, 200.0);
    for _ in 0..30 {
        step_surface_body(
            &mut body,
            &world,
            &params,
            MotionFrame::from_acceleration(Vec2::new(0.0, 1450.0)).expect("non-zero acceleration"),
            SurfaceInputs {
                local_axes: crate::LocalAxes::new(0.0, 0.0),
                jump_pressed: false,
            },
            DT,
            None,
        );
    }
    assert!(body.riding(), "a landing at the tip is a landing");
}

/// Arc length does not name a unique frame at a polyline joint. A zero-speed
/// rider must settle onto the adjacent branch that actually supports it, rather
/// than inherit `frame_at`'s arbitrary pre-join tie and lose every grounded
/// affordance.
#[test]
fn zero_speed_at_a_joint_chooses_support_and_keeps_jump_and_walk_available() {
    // Authored upward wall into a rightward floor. At the joint `frame_at`
    // historically returns the wall segment (`s <= len`), whose horizontal
    // normal carries no gravity load. The floor immediately after the same
    // vertex is valid support.
    let chain = SurfaceChain::open(
        "wall-to-floor",
        vec![
            Vec2::new(200.0, 400.0),
            Vec2::new(200.0, 250.0),
            Vec2::new(600.0, 250.0),
        ],
    );
    let joint_s = chain.segment_length(0);
    let floor_frame = chain.frame_at(joint_s + joint_nudge(joint_s));
    assert_eq!(floor_frame.segment, 1);
    let world = world_with_chains(vec![chain]);
    let radius = 14.0;
    let resting = SurfaceBody {
        pos: floor_frame.point + floor_frame.normal * radius,
        vel: Vec2::ZERO,
        radius,
        depth_lane: 0,
        motion: SurfaceMotion::Riding {
            on: SurfaceRef::Chain(0),
            s: joint_s,
            v_t: 0.0,
        },
        route_memory: None,
        occlusions: DepthOcclusions::default(),
    };
    let params = MomentumParams::default();

    let mut idle = resting;
    let mut contacts = Vec::new();
    step_surface_body(
        &mut idle,
        &world,
        &params,
        MotionFrame::from_acceleration(G).expect("non-zero acceleration"),
        SurfaceInputs::default(),
        DT,
        Some(&mut contacts),
    );
    assert!(
        idle.riding(),
        "resting on the supported side must stay grounded"
    );
    assert!(contacts
        .iter()
        .any(|contact| matches!(contact.source, ContactSource::Chain { segment: 1, .. })));

    let mut walking = resting;
    step_surface_body(
        &mut walking,
        &world,
        &params,
        MotionFrame::from_acceleration(G).expect("non-zero acceleration"),
        SurfaceInputs {
            local_axes: crate::LocalAxes::new(1.0, 0.0),
            jump_pressed: false,
        },
        DT,
        None,
    );
    let SurfaceMotion::Riding { s, v_t, .. } = walking.motion else {
        panic!("walking onto the floor branch must stay attached");
    };
    assert!(
        s > joint_s && v_t > 0.0,
        "run intent advances off the joint"
    );

    let mut jumping = resting;
    step_surface_body(
        &mut jumping,
        &world,
        &params,
        MotionFrame::from_acceleration(G).expect("non-zero acceleration"),
        SurfaceInputs {
            local_axes: crate::LocalAxes::ZERO,
            jump_pressed: true,
        },
        DT,
        None,
    );
    assert!(!jumping.riding(), "jump must leave the supported joint");
    assert!(jumping.vel.y < 0.0, "jump launches away from the floor");

    let mut leaving = resting;
    step_surface_body(
        &mut leaving,
        &world,
        &params,
        MotionFrame::from_acceleration(G).expect("non-zero acceleration"),
        SurfaceInputs {
            local_axes: crate::LocalAxes::new(-1.0, 0.0),
            jump_pressed: false,
        },
        DT,
        None,
    );
    assert!(
        !leaving.riding(),
        "intent toward the unsupported wall branch must shed instead of pinning the body"
    );
    assert!(
        leaving.vel.x < 0.0 && leaving.vel.y.abs() < 1.0,
        "walking off keeps the supporting floor tangent instead of launching down the adjacent wall: {:?}",
        leaving.vel
    );
}

/// A body must be able to cross a joint anywhere on a long chain.
///
/// `advance_riding` nudges past a joint so `frame_at` resolves the segment it entered. On a
/// long chain the nudge rounded back to the joint, `to_join` stayed 0, and the bounded walk
/// spun out without advancing: the body froze ON the joint, still `Riding`, still carrying its
/// velocity.
///
/// The valley tests never caught it because their joints sit at s ≈ 500, where
/// `1e-4` is comfortably many ULPs.
#[test]
fn a_body_crosses_a_joint_far_along_a_long_chain_in_both_directions() {
    // A flat run, then a gentle bend, then more flat — the joint at s ≈ 1500.
    let chain = SurfaceChain::open(
        "long",
        vec![
            Vec2::new(0.0, 400.0),
            Vec2::new(1500.0, 400.0),
            Vec2::new(2500.0, 380.0),
        ],
    );
    let world = world_with_chains(vec![chain]);
    let params = frictionless();

    for (start_s, v_t, name) in [(1400.0, 600.0, "forward"), (1600.0, -600.0, "backward")] {
        let mut body = ride(0, start_s, v_t, &world, 14.0);
        let x0 = body.pos.x;
        for _ in 0..60 {
            step_surface_body(
                &mut body,
                &world,
                &params,
                MotionFrame::from_acceleration(G).expect("non-zero acceleration"),
                SurfaceInputs {
                    local_axes: crate::LocalAxes::new(v_t.signum(), 0.0),
                    jump_pressed: false,
                },
                DT,
                None,
            );
        }
        let travelled = (body.pos.x - x0) * v_t.signum();
        assert!(
            travelled > 400.0,
            "{name}: the body moved {travelled:.1}px in one second at 600px/s — \
             it stalled on the joint at s≈1500"
        );
        assert!(body.riding(), "{name}: it should still be on the chain");
    }
}

/// The nudge is representable wherever it is applied. A nudge smaller than one
/// ULP is a nudge that never happened.
#[test]
fn the_joint_nudge_always_moves_the_arc_length() {
    for s in [0.0_f32, 1.0, 100.0, 857.0, 10_000.0, 1_000_000.0] {
        let n = joint_nudge(s);
        assert!(s + n > s, "nudge {n} vanished at s={s}");
        assert!(
            s - n < s || s == 0.0,
            "nudge {n} vanished downward at s={s}"
        );
    }
}

/// Joint stabilization is a zero-speed ambiguity resolver, not an alternate
/// crossing path. A moving rider must remain exactly on the joint so
/// `advance_riding` can apply the convex corner rule; nudging it onto the wall
/// is what regressed both flush-block handoff and ordinary ledge departure.
#[test]
fn moving_riders_are_not_preselected_onto_a_joint_branch() {
    let block = floor_block(Vec2::new(0.0, 500.0), Vec2::new(400.0, 100.0));
    let chain = block.boundary_chain();
    let top_right_s = chain.segment_length(0);

    for speed in [-600.0, 600.0] {
        assert_eq!(
            stabilize_joint_rest(&chain, top_right_s, speed, speed.signum(), G),
            top_right_s,
            "moving riders must reach the joint classifier unchanged"
        );
    }
}

#[test]
fn route_bias_is_acceleration_frame_vertical_not_surface_transverse() {
    assert!(
        route_bias_direction(gframe(G), Vec2::X).is_none(),
        "Right is locomotion even while the ridden tangent is diagonal"
    );
    assert!(
        route_bias_direction(gframe(G), -Vec2::X).is_none(),
        "Left is locomotion even while the ridden tangent is diagonal"
    );

    let up = route_bias_direction(gframe(G), Vec2::new(1.0, -1.0))
        .expect("Up supplies a route override");
    assert!(up.dot(Vec2::new(0.0, -1.0)) > 0.999);

    // Under sideways gravity, screen/world Y is the locomotion-transverse axis,
    // but it is not body Up/Down. Route bias rotates with the acceleration
    // frame. The kernel now hands the policy an ALREADY-LOCAL axis, so the
    // world-space stimuli are expressed through `to_local` at the boundary.
    let sideways = gframe(Vec2::new(1450.0, 0.0));
    assert!(route_bias_direction(sideways, sideways.to_local(Vec2::Y)).is_none());
    let body_up = route_bias_direction(sideways, sideways.to_local(Vec2::new(-1.0, 1.0)))
        .expect("body-local Up rotates with gravity");
    assert!(body_up.dot(-Vec2::X) > 0.999);
}

#[test]
fn route_junction_uses_vertical_steering_and_preserves_default_continuation() {
    let chain = route_switch_chain();
    assert!(chain.validate().is_empty(), "{:?}", chain.validate());
    let world = world_with_chains(vec![chain.clone()]);
    let on = SurfaceRef::Chain(0);

    // Forward arrival from the left ramp: up-right enters the loop occurrence,
    // down-right skips to the runout occurrence.
    let loop_branch =
        choose_route_branch(&world, on, 1, 0, 1.0, gframe(G), Vec2::new(1.0, -1.0), None)
            .expect("entry is an authored junction");
    assert_eq!(loop_branch.vertex, 1);
    assert_eq!(loop_branch.direction, 1.0);
    assert!(loop_branch.is_default);

    let bypass = choose_route_branch(&world, on, 1, 0, 1.0, gframe(G), Vec2::new(1.0, 1.0), None)
        .expect("entry is an authored junction");
    assert_eq!(bypass.vertex, 4);
    assert_eq!(bypass.direction, 1.0);
    assert!(!bypass.is_default);

    // Reverse arrival from the right runout: up-left takes the loop; down-left
    // chooses the descending ramp. Neutral steering keeps the authored loop
    // continuation on first arrival, then the authored ramp continuation after
    // one reverse revolution rather than spinning again.
    let reverse_loop = choose_route_branch(
        &world,
        on,
        4,
        4,
        -1.0,
        gframe(G),
        Vec2::new(-1.0, -1.0),
        None,
    )
    .expect("closure is an authored junction");
    assert_eq!(reverse_loop.vertex, 4);
    assert_eq!(reverse_loop.direction, -1.0);
    assert!(reverse_loop.is_default);

    let reverse_ramp = choose_route_branch(
        &world,
        on,
        4,
        4,
        -1.0,
        gframe(G),
        Vec2::new(-1.0, 1.0),
        None,
    )
    .expect("closure is an authored junction");
    assert_eq!(reverse_ramp.vertex, 1);
    assert_eq!(reverse_ramp.direction, -1.0);
    assert!(!reverse_ramp.is_default);

    let after_reverse_lap = choose_route_branch(
        &world,
        on,
        1,
        1,
        -1.0,
        gframe(G),
        Vec2::new(-1.0, 0.0),
        None,
    )
    .expect("entry is an authored junction");
    assert_eq!(after_reverse_lap.vertex, 1);
    assert_eq!(after_reverse_lap.direction, -1.0);
    assert!(
        after_reverse_lap.is_default,
        "world-horizontal Left on a diagonal loop tangent is locomotion, not a downward route request"
    );

    let after_forward_lap =
        choose_route_branch(&world, on, 4, 3, 1.0, gframe(G), Vec2::new(1.0, 0.0), None)
            .expect("closure is an authored junction");
    assert_eq!(after_forward_lap.vertex, 4);
    assert_eq!(after_forward_lap.direction, 1.0);
    assert!(
        after_forward_lap.is_default,
        "holding only along the travel direction must preserve the forward exit"
    );

    let entry_s = chain.arc_at_vertex(1);
    let closure_s = chain.arc_at_vertex(4);
    let (stopped_on, stopped_bypass, taken) =
        choose_route_branch_at_rest(&world, on, entry_s, 0.0, gframe(G), Vec2::new(1.0, 1.0))
            .expect("held direction selects a route from rest");
    assert_eq!(
        (taken.chain, taken.vertex, taken.direction),
        (0, 4, 1),
        "the rest switch reports the half-edge it took for the route memory"
    );
    assert_eq!(stopped_on, on);
    assert!(
        stopped_bypass > closure_s,
        "down-right selects the runout even with zero momentum"
    );
}

#[test]
fn route_junction_looks_past_a_shared_tangent_before_honoring_steering() {
    let chain = shared_tangent_route_switch_chain();
    let world = world_with_chains(vec![chain]);
    let on = SurfaceRef::Chain(0);

    let up = choose_route_branch(&world, on, 1, 0, 1.0, gframe(G), Vec2::new(1.0, -1.0), None)
        .expect("entry is an authored junction");
    assert_eq!(up.vertex, 1, "up-right selects the rising route");

    let down = choose_route_branch(&world, on, 1, 0, 1.0, gframe(G), Vec2::new(1.0, 1.0), None)
        .expect("entry is an authored junction");
    assert_eq!(down.vertex, 4, "down-right selects the descending route");

    let horizontal = choose_route_branch(&world, on, 1, 0, 1.0, gframe(G), Vec2::X, None)
        .expect("entry is an authored junction");
    assert_eq!(horizontal.vertex, 1);
    assert!(
        horizontal.is_default,
        "horizontal input cannot distinguish routes with a shared tangent, so it preserves authored continuation"
    );
}

#[test]
fn cross_chain_junction_selects_a_ramp_without_an_airborne_hop() {
    let floor = SurfaceChain::open(
        "floor-route",
        vec![Vec2::new(-100.0, 0.0), Vec2::ZERO, Vec2::new(120.0, 0.0)],
    );
    let ramp = SurfaceChain::open(
        "raised-route",
        vec![Vec2::ZERO, Vec2::new(16.0, 0.0), Vec2::new(100.0, -80.0)],
    )
    .with_junctions(vec![SurfaceJunction::across(vec![
        SurfacePort::local(0),
        SurfacePort::chain(0, 1),
    ])]);
    let world = world_with_chains(vec![floor, ramp]);
    let floor_on = SurfaceRef::Chain(0);
    let branch_s = world.chains[0].arc_at_vertex(1);
    let params = frictionless();

    let raised = advance_riding(
        &world,
        floor_on,
        branch_s - 1.0,
        4.0,
        240.0,
        MotionFrame::from_acceleration(G).expect("non-zero acceleration"),
        &params,
        14.0,
        Vec2::new(1.0, -1.0),
        &mut None,
    );
    let RideOutcome::Riding { on, s, v_t } = raised else {
        panic!("a route junction transfers while riding; it is not a jump");
    };
    assert_eq!(on, SurfaceRef::Chain(1));
    assert!(s > 0.0, "the rider advanced onto the raised chain");
    assert!(v_t > 0.0, "the transfer preserves forward momentum");

    let flat = advance_riding(
        &world,
        floor_on,
        branch_s - 1.0,
        4.0,
        240.0,
        MotionFrame::from_acceleration(G).expect("non-zero acceleration"),
        &params,
        14.0,
        Vec2::X,
        &mut None,
    );
    let RideOutcome::Riding { on, s, .. } = flat else {
        panic!("the flat continuation remains rideable");
    };
    assert_eq!(on, floor_on);
    assert!(
        s > branch_s,
        "holding horizontally continues along the floor"
    );
}

#[test]
fn route_junction_changes_arc_occurrence_without_reversing_speed() {
    let chain = route_switch_chain();
    let entry_s = chain.arc_at_vertex(1);
    let closure_s = chain.arc_at_vertex(4);
    let world = world_with_chains(vec![chain]);
    let on = SurfaceRef::Chain(0);
    let params = frictionless();

    let bypass = advance_riding(
        &world,
        on,
        entry_s - 1.0,
        4.0,
        240.0,
        MotionFrame::from_acceleration(G).expect("non-zero acceleration"),
        &params,
        14.0,
        Vec2::new(1.0, 1.0),
        &mut None,
    );
    let RideOutcome::Riding {
        on: result_on,
        s,
        v_t,
    } = bypass
    else {
        panic!("an authored switch is a guided route, not a launch");
    };
    assert_eq!(result_on, on);
    assert!(s > closure_s, "down-right selected the runout occurrence");
    assert!(v_t > 0.0, "route transfer preserves forward speed");

    let ramp = advance_riding(
        &world,
        on,
        closure_s + 1.0,
        -4.0,
        -240.0,
        MotionFrame::from_acceleration(G).expect("non-zero acceleration"),
        &params,
        14.0,
        Vec2::new(-1.0, 1.0),
        &mut None,
    );
    let RideOutcome::Riding {
        on: result_on,
        s,
        v_t,
    } = ramp
    else {
        panic!("an authored switch is a guided route, not a launch");
    };
    assert_eq!(result_on, on);
    assert!(
        s < entry_s,
        "down-left selected the descending ramp occurrence"
    );
    assert!(v_t < 0.0, "route transfer preserves reverse speed");
}

fn lane_rail(name: &str, lane: i8) -> SurfaceChain {
    SurfaceChain::open(
        name,
        vec![Vec2::new(-100.0, 100.0), Vec2::new(100.0, 100.0)],
    )
    .with_segment_depths(vec![lane])
}

#[test]
fn launch_occlusions_collect_only_coincident_foreign_track() {
    let far_rail = SurfaceChain::open(
        "far-front",
        vec![Vec2::new(-100.0, 400.0), Vec2::new(100.0, 400.0)],
    )
    .with_segment_depths(vec![2]);
    let world = world_with_chains(vec![
        lane_rail("back", -1),
        lane_rail("base", 0),
        lane_rail("own", 1),
        far_rail,
    ]);
    // 10px above the stacked rails with radius 12: spatially coincident.
    let pos = Vec2::new(0.0, 90.0);
    let occlusions = collect_occlusions(&world, pos, 12.0, 1, Vec2::ZERO, 1.0 / 60.0);
    // Only the coincident FOREIGN NON-ZERO lane is suppressed: the base plane
    // is every layer at once (suppressing it could drop a flight out of the
    // world), the body's own lane is the layer it launched in, and the far
    // rail is beyond the launch envelope.
    assert_eq!(
        occlusions.iter().collect::<Vec<_>>(),
        vec![OcclusionSpan {
            chain: 0,
            first_segment: 0,
            last_segment: 0,
        }]
    );
}

#[test]
fn occlusions_release_only_after_separation() {
    let world = world_with_chains(vec![lane_rail("back", -1)]);
    let mut body = SurfaceBody::new(Vec2::new(0.0, 90.0), 12.0);
    body.depth_lane = 1;
    body.occlusions = collect_occlusions(&world, body.pos, body.radius, 1, Vec2::ZERO, 1.0 / 60.0);
    assert!(!body.occlusions.is_empty(), "the rail starts coincident");

    // Still overlapping: the span survives the release pass.
    release_cleared_occlusions(&mut body, &world, 1.0 / 60.0);
    assert!(!body.occlusions.is_empty(), "no separation, no release");

    // Separated by more than the body's one-tick reach: solid again, forever.
    body.pos = Vec2::new(0.0, 40.0);
    release_cleared_occlusions(&mut body, &world, 1.0 / 60.0);
    assert!(body.occlusions.is_empty(), "separation releases the span");
}

#[test]
fn airborne_sweep_is_lane_blind_except_launch_occlusions() {
    let center = Vec2::new(0.0, 60.0);
    let delta = Vec2::new(0.0, 80.0);
    let world = world_with_chains(vec![lane_rail("back", -1)]);

    // The visible track is solid from the air no matter which lane the
    // flight started on — the player cannot perceive lane membership.
    let hit = first_circle_hit(
        &world,
        center,
        12.0,
        1,
        delta,
        &DepthOcclusions::default(),
        Vec2::new(0.0, 1.0),
    )
    .expect("airborne collision is lane-blind");
    assert!(matches!(
        hit.what,
        CircleHitTarget::Chain {
            chain: 0,
            segment: 0
        }
    ));

    // …except track the launch was coincident with (the loop-mouth crossover
    // no-snag guarantee): suppressed until the flight separates.
    let mut occlusions = DepthOcclusions::default();
    occlusions.push(OcclusionSpan {
        chain: 0,
        first_segment: 0,
        last_segment: 0,
    });
    assert!(
        first_circle_hit(
            &world,
            center,
            12.0,
            1,
            delta,
            &occlusions,
            Vec2::new(0.0, 1.0)
        )
        .is_none(),
        "a launch-coincident foreign rail is not a hit until the flight clears it"
    );
}

#[test]
fn landing_ties_prefer_own_lane_then_base_plane() {
    let center = Vec2::new(0.0, 60.0);
    let delta = Vec2::new(0.0, 80.0);
    let no_occlusions = DepthOcclusions::default();

    let all = world_with_chains(vec![
        lane_rail("back", -1),
        lane_rail("center", 0),
        lane_rail("front", 1),
    ]);
    let hit = first_circle_hit(
        &all,
        center,
        12.0,
        1,
        delta,
        &no_occlusions,
        Vec2::new(0.0, 1.0),
    )
    .expect("three coincident rails");
    assert!(
        matches!(
            hit.what,
            CircleHitTarget::Chain {
                chain: 2,
                segment: 0
            }
        ),
        "on a tie the last-ridden lane beats every other layer"
    );

    let without_own = world_with_chains(vec![lane_rail("back", -1), lane_rail("center", 0)]);
    let hit = first_circle_hit(
        &without_own,
        center,
        12.0,
        1,
        delta,
        &no_occlusions,
        Vec2::new(0.0, 1.0),
    )
    .expect("two coincident rails");
    assert!(
        matches!(
            hit.what,
            CircleHitTarget::Chain {
                chain: 1,
                segment: 0
            }
        ),
        "without an own-lane candidate the base plane beats a foreign lane"
    );
}

#[test]
fn toi_zero_tangent_scrapes_are_not_recaptured_as_landings() {
    let normal = Vec2::new(0.0, -1.0);
    let center = Vec2::new(0.0, -15.8);
    let tangent_scrape = Vec2::new(10.0, 0.5);
    assert!(grazing_chain_contact_at_release(
        center,
        16.0,
        Vec2::ZERO,
        normal,
        tangent_scrape,
        0.0,
    ));

    assert!(
        grazing_chain_contact_at_release(
            Vec2::new(0.0, -16.0),
            16.0,
            Vec2::ZERO,
            normal,
            tangent_scrape,
            0.0,
        ),
        "EXACT tangency is the canonical release state: a body launched from a \
         joint is tangent with zero penetration, and recapturing it there is \
         the every-tick attach/shed pin"
    );

    assert!(
        !grazing_chain_contact_at_release(
            center,
            16.0,
            Vec2::ZERO,
            normal,
            Vec2::new(1.0, 10.0),
            0.0,
        ),
        "a meaningful into-surface impact is a real landing"
    );
    assert!(
        !grazing_chain_contact_at_release(center, 16.0, Vec2::ZERO, normal, tangent_scrape, 0.25,),
        "a later impact is not the numerical release contact"
    );
}

#[test]
fn segment_scoped_projection_preserves_the_route_occurrence_at_a_crossover() {
    let chain = route_switch_chain();
    let point = Vec2::ZERO;
    let entry_s = project_to_segment(&chain, 0, point);
    let runout_s = project_to_segment(&chain, 4, point);
    assert_eq!(chain.frame_at(entry_s).segment, 0);
    assert_eq!(chain.frame_at(runout_s).segment, 4);
    assert!(
        runout_s - entry_s > 100.0,
        "the same screen-space point retains distinct topological arc positions"
    );
}

#[test]
fn a_falling_momentum_body_lands_on_a_one_way_platform_head() {
    let platform =
        crate::world::Block::one_way("gantry", Vec2::new(-60.0, 100.0), Vec2::new(120.0, 14.0));
    let world = World::new(
        "one-way-test",
        Vec2::new(4000.0, 4000.0),
        Vec2::ZERO,
        vec![platform],
    );

    // Falling from above: the head face is a landing.
    let mut body = SurfaceBody::new(Vec2::new(0.0, 60.0), 12.0);
    body.vel = Vec2::new(0.0, 300.0);
    for _ in 0..30 {
        step_surface_body(
            &mut body,
            &world,
            &frictionless(),
            gframe(G),
            SurfaceInputs::default(),
            DT,
            None,
        );
    }
    assert!(
        matches!(
            body.motion,
            SurfaceMotion::Riding {
                on: SurfaceRef::Block(0),
                ..
            }
        ),
        "a one-way platform head catches a falling momentum body: {:?}",
        body.motion
    );

    // Rising from below: the platform is air (one-way semantics emerge from
    // the same one-sidedness chains have).
    let mut body = SurfaceBody::new(Vec2::new(0.0, 160.0), 12.0);
    body.vel = Vec2::new(0.0, -700.0);
    for _ in 0..8 {
        step_surface_body(
            &mut body,
            &world,
            &frictionless(),
            gframe(G),
            SurfaceInputs::default(),
            DT,
            None,
        );
    }
    assert!(
        matches!(body.motion, SurfaceMotion::Airborne) && body.pos.y < 90.0,
        "a rising body passes through a one-way platform: {:?} at {:?}",
        body.motion,
        body.pos
    );
}

#[test]
fn a_normal_dominant_pad_launches_a_rider_keeping_run_speed() {
    let flat = SurfaceChain::open(
        "flat",
        vec![Vec2::new(-500.0, 300.0), Vec2::new(500.0, 300.0)],
    );
    let world = world_with_chains(vec![flat]);
    let mut body = ride(0, 500.0, 600.0, &world, 14.0);
    body.vel = Vec2::new(600.0, 0.0);

    // A vertical spring: normal-dominant in the local frame. The rider
    // launches with the spring's speed while KEEPING its run momentum.
    apply_pad_impulse(&world, &mut body, Vec2::new(0.0, -1000.0), DT);
    assert!(
        matches!(body.motion, SurfaceMotion::Airborne),
        "a spring launches the rider: {:?}",
        body.motion
    );
    assert!(
        (body.vel - Vec2::new(600.0, -1000.0)).length() < 1.0,
        "vertical spring sets vertical speed and keeps run speed: {:?}",
        body.vel
    );

    // Idempotent while overlapping: a second application changes nothing.
    let before = body.vel;
    apply_pad_impulse(&world, &mut body, Vec2::new(0.0, -1000.0), DT);
    assert!(
        (body.vel - before).length() < 1.0e-3,
        "pad application is a fixed point while overlapping"
    );
}

#[test]
fn a_tangent_dominant_pad_boosts_the_ride_without_breaking_it() {
    let flat = SurfaceChain::open(
        "flat",
        vec![Vec2::new(-500.0, 300.0), Vec2::new(500.0, 300.0)],
    );
    let world = world_with_chains(vec![flat]);
    let mut body = ride(0, 500.0, 400.0, &world, 14.0);
    body.vel = Vec2::new(400.0, 0.0);

    apply_pad_impulse(&world, &mut body, Vec2::new(1120.0, -260.0), DT);
    assert!(
        matches!(body.motion, SurfaceMotion::Riding { v_t, .. } if (v_t - 1120.0).abs() < 1.0),
        "a floor booster boosts tangential speed and keeps the ride: {:?}",
        body.motion
    );
}

#[test]
fn an_airborne_pad_impulse_keeps_perpendicular_momentum() {
    let world = world_with_chains(vec![]);
    let mut body = SurfaceBody::new(Vec2::new(0.0, 0.0), 14.0);
    body.vel = Vec2::new(500.0, 300.0);

    // Jumping onto a vertical spring keeps horizontal speed.
    apply_pad_impulse(&world, &mut body, Vec2::new(0.0, -900.0), DT);
    assert!(
        (body.vel - Vec2::new(500.0, -900.0)).length() < 1.0,
        "airborne spring keeps the perpendicular component: {:?}",
        body.vel
    );
}

/// A rider stops at a wall instead of running through it.
///
/// He ran through the right wall, off the end of the floor, and fell forever. The riding arm knew
/// only the surface under the body: the airborne arm had swept solid blocks since blocks became
/// surfaces, and the riding arm never did.
///
/// This is not a versus-stage problem. Any room built out of blocks — which is
/// every room the LDtk importer produces — could not contain a momentum
/// character, so the motion model was unusable outside a hand-authored chain
/// course.
#[test]
fn a_rider_is_stopped_by_a_wall_and_does_not_leave_the_room() {
    let floor = floor_block(Vec2::new(0.0, 500.0), Vec2::new(960.0, 100.0));
    let wall = crate::world::Block::solid("wall", Vec2::new(944.0, 0.0), Vec2::new(16.0, 560.0));
    let world = world_with_blocks(vec![floor, wall]);
    let params = frictionless();
    let mut body = SurfaceBody::new(Vec2::new(200.0, 400.0), 14.0);
    let frame = MotionFrame::from_acceleration(G).expect("non-zero acceleration");

    for _ in 0..30 {
        step_surface_body(
            &mut body,
            &world,
            &params,
            frame,
            SurfaceInputs::default(),
            DT,
            None,
        );
    }
    assert!(body.riding(), "the body never grounded on the floor");

    // Run right, hard, for long enough to cross the whole room several times.
    let running = SurfaceInputs {
        local_axes: crate::LocalAxes::new(1.0, 0.0),
        jump_pressed: false,
    };
    for _ in 0..600 {
        step_surface_body(&mut body, &world, &params, frame, running, DT, None);
    }

    assert!(
        body.pos.x < 944.0,
        "the rider passed through the wall at x=944 and is at x={:.1} — a \
         momentum character cannot be contained by any room made of blocks",
        body.pos.x
    );
    assert!(
        body.riding(),
        "the rider left the ground; running into a wall must not shed it into \
         a fall off the end of the world"
    );
    assert!(
        body.pos.x > 900.0,
        "the rider stopped at x={:.1}, nowhere near the wall — it is being \
         blocked by something else, so this test would pass even if the wall \
         were removed",
        body.pos.x
    );
}

/// A rider on an authored CHAIN is still stopped by a wall the chain never
/// traced.
///
/// The obstruction sweep was originally scoped to bodies riding BLOCKS, because
/// a chain is an authored route and the blocks under it are the geometry it was
/// drawn over — treating those as obstructions pins a rider mid-course, which
/// the speedway oracles catch loudly.
///
/// But that scoping made every block invisible to a chain rider, including walls
/// the chain has nothing to do with. A room that mixes a guide chain with block
/// walls is an ordinary LDtk composition, and this is that room: a chain drawn
/// along a floor, and a wall standing on it that the chain stops short of.
#[test]
fn a_chain_rider_is_stopped_by_a_wall_the_chain_was_never_drawn_over() {
    let floor_top = 500.0;
    // The guide chain traces the floor and ENDS before the wall.
    let guide = SurfaceChain::open(
        "guide",
        vec![Vec2::new(0.0, floor_top), Vec2::new(900.0, floor_top)],
    );
    let mut world = world_with_blocks(vec![
        floor_block(Vec2::new(0.0, floor_top), Vec2::new(960.0, 100.0)),
        crate::world::Block::solid("wall", Vec2::new(600.0, 0.0), Vec2::new(16.0, 520.0)),
    ]);
    world.chains.push(guide);

    let params = frictionless();
    let frame = MotionFrame::from_acceleration(G).expect("non-zero acceleration");
    let mut body = ride(0, 100.0, 0.0, &world, 14.0);

    let running = SurfaceInputs {
        local_axes: crate::LocalAxes::new(1.0, 0.0),
        jump_pressed: false,
    };
    for _ in 0..600 {
        step_surface_body(&mut body, &world, &params, frame, running, DT, None);
    }

    assert!(
        body.pos.x < 600.0,
        "the rider passed through the wall at x=600 and is at x={:.1} — a chain \
         does not make every block in the room intangible",
        body.pos.x
    );
    assert!(
        body.pos.x > 520.0,
        "the rider stopped at x={:.1}, nowhere near the wall — it is being held \
         by the chain's own floor, so this would pass with the wall removed",
        body.pos.x
    );
}

// ── External launches (knockback), ──────────────────────────────────────

/// A flat floor and a body running along it, which is the situation every
/// reported "no knockback" complaint describes.
fn running_on_flat() -> (World, SurfaceBody) {
    let flat = SurfaceChain::open(
        "flat",
        vec![Vec2::new(-500.0, 300.0), Vec2::new(500.0, 300.0)],
    );
    let world = world_with_chains(vec![flat]);
    let mut body = ride(0, 500.0, 600.0, &world, 14.0);
    body.vel = Vec2::new(600.0, 0.0);
    (world, body)
}

/// Writing a launch into `SurfaceBody::vel` and stepping does NOT launch a riding body — `vel` is
/// derived from `v_t` while `Riding`, so the step republishes it and the impulse is gone.
///
/// Kept as a test because the fix is a channel, not a line: if someone later
/// "simplifies" the launch back into a velocity write, this is what says no.
#[test]
fn writing_velocity_on_a_riding_body_does_not_launch_it() {
    let (world, mut body) = running_on_flat();
    let params = frictionless();

    body.vel = Vec2::new(360.0, -260.0); // a textbook knockback: back and up
    step_surface_body(
        &mut body,
        &world,
        &params,
        MotionFrame::from_acceleration(G).expect("non-zero acceleration"),
        SurfaceInputs::default(),
        DT,
        None,
    );

    assert!(
        matches!(body.motion, SurfaceMotion::Riding { .. }),
        "the write did not break the ride: {:?}",
        body.motion
    );
    assert!(
        body.vel.y.abs() < 1.0,
        "and the upward half was republished away — vel is DERIVED while riding: \
         {:?}",
        body.vel
    );
}

///  The same launch through the model's own channel does what a hit should.
#[test]
fn an_external_launch_takes_a_riding_body_off_the_surface() {
    let (world, mut body) = running_on_flat();
    let launch = Vec2::new(360.0, -260.0);

    apply_external_launch(&world, &mut body, launch, DT);

    assert!(
        matches!(body.motion, SurfaceMotion::Airborne),
        "a hit with an off-surface component ends the ride: {:?}",
        body.motion
    );
    assert!(
        (body.vel - launch).length() < 1.0,
        "and the body leaves with the launch it was given: {:?}",
        body.vel
    );
}

///  The rule that makes this a sibling of `apply_pad_impulse` and not the same
/// function. A pad's tangent-dominant case replaces `v_t` only when that makes
/// the body FASTER — a booster declines to slow you. A hit must not decline, or
/// being shoved while sprinting does nothing at all.
#[test]
fn a_tangential_launch_overrides_the_run_even_when_it_is_slower() {
    let (world, mut body) = running_on_flat();
    // Running at +600 along the tangent; shoved backwards at 200.
    apply_external_launch(&world, &mut body, Vec2::new(-200.0, 0.0), DT);

    let SurfaceMotion::Riding { v_t, .. } = body.motion else {
        panic!(
            "a purely tangential shove keeps the body on the floor: {:?}",
            body.motion
        );
    };
    assert!(
        (v_t + 200.0).abs() < 1.0,
        "the hit SETS the run speed rather than declining to slow it: {v_t}"
    );

    // And the pad, given the identical impulse, declines — which is the whole
    // reason these are two functions.
    let (world, mut pad_body) = running_on_flat();
    apply_pad_impulse(&world, &mut pad_body, Vec2::new(-200.0, 0.0), DT);
    let SurfaceMotion::Riding { v_t: pad_v_t, .. } = pad_body.motion else {
        panic!("the pad kept the ride too");
    };
    assert!(
        (pad_v_t - 600.0).abs() < 1.0,
        "a booster slower than the run leaves it alone: {pad_v_t}"
    );
}

// ---- D-BLINK-WALL-UNGUARDED: the rideability and merging arms ----

/// Drop a momentum body from `from` onto whatever `blocks` contains, and say
/// whether it ended up riding.
fn drops_onto(blocks: Vec<crate::world::Block>) -> SurfaceBody {
    let world = world_with_blocks(blocks);
    let params = frictionless();
    let mut body = SurfaceBody::new(Vec2::new(200.0, 400.0), 14.0);
    for _ in 0..60 {
        step_surface_body(
            &mut body,
            &world,
            &params,
            MotionFrame::from_acceleration(G).expect("non-zero acceleration"),
            SurfaceInputs::default(),
            DT,
            None,
        );
    }
    body
}

fn blink_ledge(min: Vec2, size: Vec2) -> crate::world::Block {
    crate::world::Block::blink_wall("blink ledge", min, size, crate::world::BlinkWallTier::Hard)
}

/// ⛔⛤ A BODY THAT CANNOT BLINK RIDES A BLINK WALL, AND NOTHING SAID SO.
///
/// `D-BLINK-WALL-UNGUARDED`. `is_full_collision_surface` admits `BlinkWall`, and
/// `surface_momentum/mod.rs:295` is where that admission becomes rideability:
/// `let rideable = is_full_collision_surface(block.kind) || OneWay`. MEASURED
/// 2026-09-11 by deleting the `BlinkWall` arm: `ambition_platformer2d_core`
/// stayed green at **548 tests** — and core is the crate that OWNS
/// `surface_momentum`, so the earlier measurement over the monolith, abilities
/// and shared_tangle had not been narrow in the right direction. There is also
/// no symbol-level assertion for it; the predicate's unit test names `Solid` and
/// `!OneWay` and stops.
///
/// ⚠ IT ASSERTS THE ARM IS LOAD-BEARING, WHICH THE ROW SAID NOBODY HAD TESTED.
/// A blink wall is *"a wall only a blink may pass"* — so it is a WALL, and a
/// wall's top face is a ledge. Standing on one is the behaviour; passing through
/// it sideways is what the blink is for.
#[test]
fn a_body_that_cannot_blink_rides_a_blink_walls_top_face() {
    // ⛔ THE CONTROL IS AN EMPTY WORLD — the absence of the subject, not a
    // different block in its place. Without it "it is riding" cannot be told
    // from a fixture that grounds a body on nothing.
    let fell = drops_onto(Vec::new());
    assert!(
        !fell.riding(),
        "a body dropped into an EMPTY world reported itself riding, so this \
         fixture cannot tell a ledge from a phantom floor"
    );

    // And a plain solid ledge of the same geometry IS ridden, or "rides" is not
    // a distinction this drop can make.
    let on_solid = drops_onto(vec![floor_block(
        Vec2::new(0.0, 500.0),
        Vec2::new(2000.0, 100.0),
    )]);
    assert!(
        on_solid.riding(),
        "the same drop onto a SOLID ledge did not ride, so the fixture is not \
         measuring the block kind"
    );

    let on_blink = drops_onto(vec![blink_ledge(
        Vec2::new(0.0, 500.0),
        Vec2::new(2000.0, 100.0),
    )]);
    assert!(
        on_blink.riding(),
        "a body with no blink fell THROUGH a blink wall's top face instead of \
         riding it: {:?}. `is_full_collision_surface` admits `BlinkWall` and \
         `surface_momentum` turns that into rideability",
        on_blink.motion
    );
    assert!(
        matches!(on_blink.motion, SurfaceMotion::Riding { on: SurfaceRef::Block(0), .. }),
        "riding the blink wall itself, not a phantom chain: {:?}",
        on_blink.motion
    );
}

/// ⛔⛤ A BLINK WALL FLUSH AGAINST A SOLID IS ONE LEDGE, NOT TWO.
///
/// The other half of `D-BLINK-WALL-UNGUARDED`: contact MERGING.
/// `surface_momentum/mod.rs:1797` decides which blocks contribute attach
/// segments at all, and `:1840` drops any segment whose probe is buried inside
/// another full-collision block — which is what makes two flush neighbours ride
/// as a single span rather than presenting an interior wall at the seam.
///
/// ⭐ IT PINS BOTH ARMS, MEASURED RATHER THAN ASSUMED — and the first version of
/// this sentence said it pinned only one. Deleting `BlinkWall` from the
/// predicate makes the blink half contribute no segments and the body leaves the
/// world at x=419, just past the seam. Separately, disabling the `:1840` burial
/// check reddens THIS TEST AND NOTHING ELSE across core's 550 — so the merge
/// that makes two flush neighbours one ledge had no other guard either.
///
/// ⛔ AND THE RUN IS BOUNDED FOR A REASON. A fixed 240 frames ran the body to
/// x=3218 — off the right end of BOTH ledges — and the "still riding" assertion
/// then failed on a body that had left the fixture. It stops at the seam and
/// refuses to assert past the far edge.
#[test]
fn a_body_rides_across_the_seam_from_a_solid_onto_a_flush_blink_wall() {
    let world = world_with_blocks(vec![
        floor_block(Vec2::new(0.0, 500.0), Vec2::new(400.0, 100.0)),
        blink_ledge(Vec2::new(400.0, 500.0), Vec2::new(400.0, 100.0)),
    ]);
    let params = frictionless();
    let mut body = SurfaceBody::new(Vec2::new(200.0, 400.0), 14.0);
    for _ in 0..60 {
        step_surface_body(
            &mut body,
            &world,
            &params,
            MotionFrame::from_acceleration(G).expect("non-zero acceleration"),
            SurfaceInputs::default(),
            DT,
            None,
        );
    }
    assert!(body.riding(), "never landed on the solid half");
    let start_x = body.pos.x;
    assert!(start_x < 400.0, "the run must START on the solid half");

    // ⛔ STOP AS SOON AS THE SEAM IS CROSSED. The first version ran a fixed 240
    // frames and ended at x=3218 — off the right end of BOTH ledges and into the
    // air — so the assertion below failed on a body that had left the fixture
    // rather than on a seam. A run long enough to cross is not a run that may
    // keep going.
    let mut crossed = false;
    for _ in 0..240 {
        step_surface_body(
            &mut body,
            &world,
            &params,
            MotionFrame::from_acceleration(G).expect("non-zero acceleration"),
            SurfaceInputs {
                local_axes: crate::LocalAxes::new(1.0, 0.0),
                jump_pressed: false,
            },
            DT,
            None,
        );
        if body.pos.x > 400.0 + 14.0 {
            crossed = true;
            break;
        }
    }
    assert!(
        crossed,
        "the run never crossed the seam at x=400 (reached {}), so this says \
         nothing about the far ledge",
        body.pos.x
    );
    assert!(
        body.pos.x < 800.0 - 14.0,
        "the body is past the RIGHT END of both ledges at {}, so 'still riding' \
         would be a claim about open air",
        body.pos.x
    );
    assert!(
        body.riding(),
        "a body ran off the world at the seam between a solid and a flush blink \
         wall: {:?} at x={}. Two flush full-collision neighbours are one ledge",
        body.motion,
        body.pos.x
    );
}

/// A wall that is ANOTHER chain stops a rider, as a block wall does. A painted
/// level lowers a step to two chains that meet at the wall's foot: a floor
/// ending there, and the wall rising from it. The rider knew only its floor,
/// ran to its end with its body already inside the wall, and the airborne
/// sweep (which skips a face whose plane the centre has crossed) let it into
/// the rock — the Act 2 cave, walked straight through.
#[test]
fn a_rider_stops_at_a_wall_that_is_another_chain() {
    // The rider runs LEFT (negative v_t) along the floor into its end at the
    // foot, x = 400, where the wall rises with its normal facing the floor.
    let floor = SurfaceChain::open(
        "floor",
        vec![Vec2::new(400.0, 300.0), Vec2::new(1400.0, 300.0)],
    );
    let wall = SurfaceChain::open("wall", vec![Vec2::new(400.0, 100.0), Vec2::new(400.0, 300.0)]);
    let world = world_with_chains(vec![floor, wall]);
    let params = frictionless();
    let radius = 24.0;
    let mut body = ride(0, 600.0, -1300.0, &world, radius);
    for _ in 0..120 {
        step_surface_body(&mut body, &world, &params, gframe(G), SurfaceInputs::default(), DT, None);
    }
    assert!(
        body.pos.x >= 400.0 + radius - 1.0,
        "the rider stays out of the wall: {:?} {:?}",
        body.pos,
        body.motion
    );
    assert!(body.pos.y < 300.0, "and on the floor, not through it: {:?}", body.pos);
}

/// The floor (px) a body riding a block floor at `speed` covers before it
/// stops, with the stick held at `stick` (negative is against the motion).
fn floor_to_stop(params: &MomentumParams, speed: f32, stick: f32) -> f32 {
    let world = world_with_blocks(vec![floor_block(Vec2::new(0.0, 500.0), Vec2::new(4000.0, 100.0))]);
    let mut body = SurfaceBody::new(Vec2::new(200.0, 400.0), 14.0);
    for _ in 0..60 {
        step_surface_body(&mut body, &world, params, gframe(G), SurfaceInputs::default(), DT, None);
    }
    let SurfaceMotion::Riding { v_t, .. } = &mut body.motion else {
        panic!("the body did not come to rest on the floor: {:?}", body.motion);
    };
    *v_t = speed;
    let start = body.pos.x;
    for _ in 0..600 {
        let input = SurfaceInputs { local_axes: crate::LocalAxes::new(stick, 0.0), jump_pressed: false };
        step_surface_body(&mut body, &world, params, gframe(G), input, DT, None);
        let SurfaceMotion::Riding { v_t, .. } = body.motion else {
            panic!("the body left the floor while it braked");
        };
        if v_t <= 1.0 {
            return body.pos.x - start;
        }
    }
    panic!("the body did not stop in ten seconds");
}

/// ⭐ A MOMENTUM BODY STOPS INSIDE THE DISTANCE ITS MODEL SAYS when it brakes
/// with the stick against the motion (`brake` 1800 is more than `friction`
/// 400), give or take one tick of travel. 571 px/s is the speed at which
/// Sanic ran off the stage in the L5 mirror. Hands off it coasts more than
/// four times as far: the control which shows the model took the stronger
/// rate. That hands-off slide is the coast distance the model says.
#[test]
fn a_momentum_body_stops_inside_the_distance_its_model_says() {
    let params = MomentumParams::default();
    let speed = 571.0;
    let model = crate::MotionModel::surface_momentum(params);
    let said = model.ground_stop_distance(speed);
    let against = floor_to_stop(&params, speed, -1.0);
    let hands_off = floor_to_stop(&params, speed, 0.0);
    let coast = model.ground_coast_distance(speed);
    assert!((hands_off - coast).abs() <= speed * DT, "hands off: {hands_off} px, the model's coast is {coast} px");
    assert!((against - said).abs() <= speed * DT, "against the motion: {against} px, the model says {said} px");
    assert!(hands_off > 4.0 * said, "hands off: {hands_off} px, the model says {said} px");
}

/// SANIC-ROLL (Q181, a committed classic roll): a roll's law is effects on
/// the momentum params the kernel reads (no drive, a share of the friction,
/// a share of the brake). From one speed on flat ground: hands off, the roll
/// coasts farther than the run's stop; held forward it does not speed up;
/// held back it brakes, more gently than a run brakes.
#[test]
fn a_rolls_law_coasts_takes_no_drive_and_brakes_when_held_back() {
    use crate::effects::{BodyEffects, EffectSource, NumericAttribute, NumericOp};
    let world = world_with_chains(vec![SurfaceChain::open(
        "flat",
        vec![Vec2::new(0.0, 300.0), Vec2::new(4000.0, 300.0)],
    )]);
    let motion = crate::movement::model::SurfaceMomentumMotion::new(MomentumParams::default());
    let mut law = BodyEffects::default();
    law.grant(EffectSource::named("test.roll_law"), &[
        (NumericAttribute::GroundAccel, NumericOp::Mul(0.0)),
        (NumericAttribute::GroundFriction, NumericOp::Mul(0.5)),
        (NumericAttribute::GroundBrake, NumericOp::Mul(0.25)),
    ], f32::MAX);
    let run = motion.params_under(&BodyEffects::default());
    let roll = motion.params_under(&law);
    assert_eq!((roll.ground_accel, roll.friction, roll.brake), (0.0, run.friction * 0.5, run.brake * 0.25));
    let go = |params: &MomentumParams, stick: f32, steps: usize| {
        let mut body = ride(0, 200.0, 600.0, &world, 12.0);
        for _ in 0..steps {
            step_surface_body(&mut body, &world, params, gframe(G), SurfaceInputs {
                local_axes: crate::LocalAxes::new(stick, 0.0),
                ..Default::default()
            }, DT, None);
        }
        let SurfaceMotion::Riding { s, v_t, .. } = body.motion else { panic!("left the ground: {body:?}") };
        (s, v_t)
    };
    // Hands off for four seconds: both have stopped, the roll much farther on.
    let ((run_s, run_v), (roll_s, roll_v)) = (go(&run, 0.0, 240), go(&roll, 0.0, 240));
    assert!(run_v.abs() < 1e-3 && roll_v.abs() < 1e-3, "both stop: run {run_v}, roll {roll_v}");
    assert!(roll_s - 200.0 > 1.5 * (run_s - 200.0), "the roll coasts farther: run {run_s}, roll {roll_s}");
    // Held forward for half a second: the run speeds up, the roll does not.
    let ((_, run_v), (_, roll_v)) = (go(&run, 1.0, 30), go(&roll, 1.0, 30));
    assert!(run_v > 600.0, "a held run accelerates: {run_v}");
    assert!((roll_v - 600.0).abs() < 1e-3, "a held roll keeps its speed, no more: {roll_v}");
    // Held back for half a second: the roll slows, and the run slows harder.
    let ((_, run_v), (_, roll_v)) = (go(&run, -1.0, 30), go(&roll, -1.0, 30));
    assert!(roll_v > 0.0 && roll_v < 600.0 - 100.0, "held back, the roll brakes: {roll_v}");
    assert!(run_v < roll_v, "a run brakes harder than a roll: run {run_v}, roll {roll_v}");
}
