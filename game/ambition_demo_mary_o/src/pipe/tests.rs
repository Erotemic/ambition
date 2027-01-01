//! Unit tests for the pipe-transit choreography. The motion is a pure function,
//! so its whole shape is checked here without a running app — what headless
//! cannot check is how the slide LOOKS.

use super::*;

#[cfg(feature = "render")]
#[test]
fn the_terrain_covers_the_body_at_the_back_of_the_pipe() {
    use ambition_platformer2d::render::rendering::{BODY_DEPTH_BAND, PlayerVisual};

    let mut app = App::new();
    app.add_systems(Update, draw_inside_the_pipe);
    let body = app.world_mut().spawn((
        PlayerVisual,
        Transform::from_xyz(32.0, 32.0, ae::view::WORLD_Z_PLAYER),
        PipeTransit { phase: TransitPhase::Centering, ..descent() },
    )).id();
    app.update();
    assert_eq!(app.world().get::<Transform>(body).unwrap().translation.z, ae::view::WORLD_Z_PLAYER);

    for phase in [TransitPhase::Swallowing, TransitPhase::Emerging, TransitPhase::Leaving] {
        app.world_mut().get_mut::<PipeTransit>(body).unwrap().phase = phase;
        app.update();
        let position = app.world().get::<Transform>(body).unwrap().translation;
        assert!(position.z + BODY_DEPTH_BAND < ae::view::WORLD_Z_BLOCK);
        assert_eq!(position.truncate(), Vec2::splat(32.0));
    }
}

const DT: f32 = 1.0 / 60.0;
const TILE: f32 = 32.0;

/// The descent tube: sink from the surface mouth, come out of the vault pipe.
fn descent() -> PipeTransit {
    PipeTransit::begin(&crate::rules::shipped_rules(), 
        ae::movement::Vec2::new(100.0, 100.0),
        // The mouth is under her: she stands on the pipe's centre line.
        ae::movement::Vec2::new(100.0, 132.0),
        ae::movement::Vec2::new(500.0, 900.0),
        // `+y` is DOWN: you sink INTO a surface pipe.
        ae::movement::Vec2::new(0.0, 1.0),
        TILE,
    )
}

/// Run a transit to completion, returning every position it passed through and
/// the tick index at which it crossed.
fn run(mut transit: PipeTransit) -> (Vec<ae::movement::Vec2>, Option<usize>) {
    let mut path = Vec::new();
    let mut crossed_at = None;
    for tick in 0..600 {
        let fx = step_pipe_transit(&crate::rules::shipped_rules(), transit, DT);
        path.push(fx.pos);
        if fx.crossed {
            assert!(crossed_at.is_none(), "a transit crosses exactly ONCE");
            crossed_at = Some(tick);
        }
        match fx.next {
            Some(next) => transit = next,
            None => return (path, crossed_at),
        }
    }
    panic!("the transit never finished");
}

/// A warp is a MOVE, not a teleport. It takes the authored time, it passes
/// through the pipe on the way, and it ends exactly where the warp promised.
#[test]
fn a_transit_slides_for_its_authored_duration_and_lands_on_the_arrival() {
    let (path, crossed_at) = run(descent());

    let ticks = path.len() as f32;
    let total = crate::rules::shipped_rules().pipe.swallow_seconds + crate::rules::shipped_rules().pipe.emerge_seconds;
    assert!(
        (ticks * DT - total).abs() < 4.0 * DT,
        "the whole transit takes about {total}s, not a frame: {}s",
        ticks * DT
    );
    assert_eq!(
        *path.last().unwrap(),
        descent().arrival,
        "and it ends exactly where the warp promised"
    );
    let crossed_at = crossed_at.expect("the transit crosses to the far pipe");
    assert!(
        ((crossed_at as f32 + 1.0) * DT - crate::rules::shipped_rules().pipe.swallow_seconds).abs() < 4.0 * DT,
        "the crossing happens once the body is fully swallowed, about {}s in",
        crate::rules::shipped_rules().pipe.swallow_seconds
    );
}

/// The body is FULLY inside the near pipe before it crosses, and starts fully
/// inside the far one — which is what lets the pipe art swallow it, so nothing
/// pops in or out of existence in the open.
#[test]
fn the_body_is_swallowed_before_it_crosses_and_emerges_from_inside_the_far_pipe() {
    let t = descent();
    let travel = crate::rules::shipped_rules().pipe.travel_tiles * TILE;
    assert_eq!(
        t.to,
        t.from + ae::movement::Vec2::new(0.0, travel),
        "the swallow sinks a whole pipe-length in"
    );
    assert_eq!(
        t.throat,
        t.arrival - ae::movement::Vec2::new(0.0, travel),
        "and the emergence starts a whole pipe-length BEHIND the arrival, inside \
         the far pipe"
    );
}

/// The exit continues the journey; it never reverses it.
///
/// down and then bounce up, and when going up you push up and then fall down."
/// That was the emergence running BACKWARDS — the throat sat on the far side of
/// the arrival, so going down a pipe dropped you below the ceiling mouth and
/// floated you up into place, and going up overshot and sank you back. Whichever
/// way a tube points, the second half must travel the SAME way as the first.
#[test]
fn the_emergence_travels_the_same_way_as_the_entry() {
    for (axis, what) in [
        (ae::movement::Vec2::new(0.0, 1.0), "down a descent tube"),
        (ae::movement::Vec2::new(0.0, -1.0), "up an ascent tube"),
    ] {
        let t = PipeTransit::begin(&crate::rules::shipped_rules(), 
            ae::movement::Vec2::new(100.0, 400.0),
            ae::movement::Vec2::new(100.0, 400.0),
            ae::movement::Vec2::new(500.0, 900.0),
            axis,
            TILE,
        );
        let entering = (t.to - t.from).normalize();
        let leaving = (t.arrival - t.throat).normalize();
        assert!(
            entering.dot(leaving) > 0.99,
            "going {what}, the body must LEAVE the far pipe the same way it entered \
             the near one (entering {entering:?}, leaving {leaving:?})"
        );
    }
}

/// The slide EASES: it starts slow, moves fastest mid-tube, and settles. A linear
/// ramp reads as a machine pulling you; this reads as a pipe.
#[test]
fn the_slide_eases_in_and_out_rather_than_moving_at_a_constant_rate() {
    let (path, _) = run(descent());
    let swallow_ticks = (crate::rules::shipped_rules().pipe.swallow_seconds / DT) as usize;
    let step = |i: usize| (path[i + 1] - path[i]).length();
    let first = step(0);
    let middle = step(swallow_ticks / 2);
    let last = step(swallow_ticks.saturating_sub(3));
    assert!(
        middle > first * 1.5 && middle > last * 1.5,
        "mid-slide must be markedly faster than either end (first {first}, middle \
         {middle}, last {last})"
    );
}

/// Both directions are the same machine. An ASCENT (screen-up into a ceiling
/// pipe) is built by pointing the axis the other way — nothing about the step
/// knows which way is down.
#[test]
fn an_ascent_is_the_same_machine_pointed_the_other_way() {
    let up = PipeTransit::begin(&crate::rules::shipped_rules(), 
        ae::movement::Vec2::new(500.0, 900.0),
        ae::movement::Vec2::new(500.0, 868.0),
        ae::movement::Vec2::new(100.0, 100.0),
        ae::movement::Vec2::new(0.0, -1.0),
        TILE,
    );
    assert!(
        up.to.y < up.from.y,
        "rising into a ceiling pipe moves the body UP the screen"
    );
    let (path, crossed) = run(up);
    assert!(crossed.is_some());
    assert_eq!(*path.last().unwrap(), up.arrival);
    assert!(
        path.iter().all(|p| p.is_finite()),
        "no NaN anywhere on the path"
    );
}

/// A transit never overshoots: every sampled position stays on the segment it is
/// easing along, so the body cannot appear outside the tube mid-slide.
#[test]
fn the_slide_never_overshoots_either_end_of_its_segment() {
    let t = descent();
    let (path, crossed_at) = run(t);
    let crossed_at = crossed_at.unwrap();
    for (i, p) in path.iter().enumerate() {
        // The crossing tick itself already reports the FAR pipe's throat, so it
        // belongs to the second segment.
        let (a, b) = if i < crossed_at {
            (t.from, t.to)
        } else {
            (t.throat, t.arrival)
        };
        let (lo, hi) = (a.y.min(b.y), a.y.max(b.y));
        assert!(
            p.y >= lo - 0.01 && p.y <= hi + 0.01,
            "tick {i} left its segment: {p:?} not within {lo}..{hi}"
        );
    }
}

/// She steps to the middle of the pipe before she goes down it (Jon,
/// 2026-10-08). A mouth is wider than she is, so she can press into it off the
/// centre line.
///
/// Measured before: the slide started where she stood, so 12 px off the line
/// she went down the pipe's wall.
#[test]
fn she_steps_to_the_centre_of_the_pipe_before_she_sinks() {
    let at = ae::movement::Vec2::new(112.0, 100.0);
    let mouth = ae::movement::Vec2::new(100.0, 132.0);
    let transit = PipeTransit::begin(&crate::rules::shipped_rules(), at, mouth, ae::movement::Vec2::new(500.0, 900.0), ae::movement::Vec2::new(0.0, 1.0), TILE);
    assert_eq!(transit.phase, TransitPhase::Centering);

    let (path, crossed_at) = run(transit);
    let crossed_at = crossed_at.expect("the transit crosses");
    let step_ticks = (crate::rules::shipped_rules().pipe.center_seconds / DT).ceil() as usize;
    // The step is across the mouth only: she does not sink while she steps.
    for (tick, pos) in path.iter().enumerate().take(step_ticks - 1) {
        assert_eq!(pos.y, at.y, "tick {tick}: she sank before she reached the centre line");
        assert!(pos.x <= at.x && pos.x >= mouth.x, "tick {tick}: the step left the way to the line ({pos:?})");
    }
    // From the end of the step to the crossing she is on the line.
    let mut sank = false;
    for (tick, pos) in path.iter().enumerate().take(crossed_at).skip(step_ticks) {
        assert!((pos.x - mouth.x).abs() < 0.001, "tick {tick}: she slides {} px off the pipe's centre line", pos.x - mouth.x);
        sank |= pos.y > at.y + TILE;
    }
    assert!(sank, "premise: she sinks into the pipe after the step");
    assert!(
        ((crossed_at as f32 + 1.0) * DT - (crate::rules::shipped_rules().pipe.center_seconds + crate::rules::shipped_rules().pipe.swallow_seconds)).abs() < 4.0 * DT,
        "the step is added before the swallow, and the swallow keeps its length"
    );
}

/// A body that stands on the centre line takes no step.
#[test]
fn a_body_on_the_centre_line_sinks_at_once() {
    let transit = descent();
    assert_eq!(transit.phase, TransitPhase::Swallowing);
    assert_eq!(transit.to, transit.swallowed);
}


/// A pipe to another level has no far pipe. She goes down it as she goes down
/// a tube, the swallow ends with the one crossing, and she stays in the pipe:
/// the transit has no end of its own, and the room she arrives in ends it.
#[test]
fn a_pipe_to_another_level_swallows_her_and_keeps_her() {
    let mut transit = PipeTransit::begin_leaving(&crate::rules::shipped_rules(), 
        ae::movement::Vec2::new(100.0, 100.0),
        ae::movement::Vec2::new(100.0, 132.0),
        ae::movement::Vec2::new(0.0, 1.0),
        TILE,
    );
    let swallowed = ae::movement::Vec2::new(100.0, 100.0 + crate::rules::shipped_rules().pipe.travel_tiles * TILE);
    let mut crossed_at = None;
    for tick in 0..600 {
        let fx = step_pipe_transit(&crate::rules::shipped_rules(), transit, DT);
        if fx.crossed {
            assert!(crossed_at.is_none(), "a transit crosses exactly ONCE");
            crossed_at = Some(tick);
            assert_eq!(fx.pos, swallowed, "the level goes when the pipe has all of her");
        }
        if crossed_at.is_some() {
            assert_eq!(fx.pos, swallowed, "she came out of a pipe that has no far end");
        }
        transit = fx.next.expect("a pipe to another level let her go");
    }
    let crossed_at: usize = crossed_at.expect("the swallow did not end");
    assert_eq!(transit.phase, TransitPhase::Leaving);
    // The same slide as a tube: no faster, no slower.
    let ticks = (crate::rules::shipped_rules().pipe.swallow_seconds / DT).round() as usize;
    assert!(crossed_at.abs_diff(ticks) <= 2, "the swallow took {crossed_at} ticks, and a tube takes {ticks}");
}
