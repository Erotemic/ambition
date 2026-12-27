//! The run: it hunts along a route that the room authors, at its own pace.
//!
//! The head keeps a place on the route and never steers at the runner, so it
//! can not stick on a sill or a shaft, and the distance to it is the runner's
//! own doing: a clean run opens it, a mistake costs it. The pace of each
//! stretch comes from the way the route goes there.

use bevy_math::Vec2;

/// Its pace along the route where it goes across, and where it goes down
/// (px/s). A little under a clean run (`tuning::MAX_RUN_SPEED`, 270: a runner
/// who dashes too gets well clear), and under a fall from ledge to ledge.
const PACE_ACROSS: f32 = 250.0;
const PACE_DOWN: f32 = 250.0;
/// The end of the route, where it gains on a runner whatever they do.
const LAST_STRETCH: f32 = 1500.0;
const PACE_LAST: f32 = 320.0;
/// It keeps its distance from a mistake for this long: after a bite it shakes
/// its head and comes on at this part of its pace.
pub(super) const BITE_REST_S: f32 = 1.7;
const REST_PACE: f32 = 0.25;
/// Its face is never farther behind the runner than this along the route, and
/// where the route goes down, `FAR_DOWN`. The picture shows 480 px behind a
/// runner and 344 above them (the zones of `throne_course.py`), so at least
/// 100 px of its face is always in it. It comes up to it at `CATCH_UP`.
const FAR: f32 = 340.0;
const FAR_DOWN: f32 = 240.0;
const CATCH_UP: f32 = 900.0;
/// It lets the runner this far past its face before it sets off.
pub(super) const HEAD_START: f32 = 240.0;
/// Its face this near the runner bites.
pub(super) const BITE_NEAR: f32 = 26.0;
/// The most it moves in a second, for any reason.
pub(super) const MAX_SPEED: f32 = 1100.0;
/// How far along the route from the last place the runner is looked for: the
/// route passes under itself, and the nearest point of all could be a storey
/// away.
const LOOK: f32 = 700.0;

/// The run's lightning keeps this beat.
pub(super) const LIGHTNING_BEAT_S: f32 = 1.5;
/// How far ahead of the runner it marks the floor. The far mark strikes before
/// a runner who keeps on gets there: it shows the beat. The near one strikes
/// where they would be: ease off or dash through.
const MARK_FAR: f32 = 340.0;
const MARK_NEAR: f32 = 250.0;

/// How far ahead the lightning marks with `left` of the route to go, or `None`
/// where the stretch asks something else. In the order they are met: the beat
/// over one wide pit; the broken bridge, alone (`None`); boards over a pit with
/// the beat where you will be, one time; the wall to climb, alone; the beat
/// again; and the stair down, where only the head is after you. The room's
/// course is `throne_course.py` of the castle's generators.
pub(super) fn lightning(left: f32) -> Option<f32> {
    match left {
        l if l > 8100.0 => None,
        l if l > 6950.0 => Some(MARK_FAR),
        l if l > 5000.0 => None,
        l if l > 4100.0 => Some(MARK_NEAR),
        l if l > 3350.0 => None,
        l if l > LAST_STRETCH => Some(MARK_FAR),
        _ => None,
    }
}

/// A line through points, by the distance along it.
pub(super) struct Route {
    points: Vec<Vec2>,
}

impl Route {
    /// The authored points, or straight from `from` to `to` in a room that
    /// authors none.
    pub fn new(authored: &[[f32; 2]], from: Vec2, to: Vec2) -> Self {
        let points = if authored.len() >= 2 { authored.iter().copied().map(Vec2::from).collect() } else { vec![from, to] };
        Self { points }
    }

    fn legs(&self) -> impl Iterator<Item = (f32, Vec2, Vec2)> + '_ {
        self.points.windows(2).scan(0.0, |start, leg| {
            let at = *start;
            *start += leg[0].distance(leg[1]);
            Some((at, leg[0], leg[1]))
        })
    }

    pub fn length(&self) -> f32 {
        self.legs().map(|(_, a, b)| a.distance(b)).sum()
    }

    /// The place `s` along it, and the way it goes there.
    pub fn at(&self, s: f32) -> (Vec2, Vec2) {
        let mut found = (self.points[0], Vec2::X);
        for (start, a, b) in self.legs() {
            let way = (b - a).normalize_or(found.1);
            if s >= start {
                found = (a + way * (s - start).min(a.distance(b)), way);
            }
        }
        found
    }

    /// How far along it `p` is, looked for within `LOOK` of `near` (anywhere
    /// when `None`).
    pub fn nearest(&self, p: Vec2, near: Option<f32>) -> f32 {
        let mut best = (f32::MAX, near.unwrap_or(0.0));
        for (start, a, b) in self.legs() {
            let len = a.distance(b);
            let (lo, hi) = near.map_or((0.0, len), |s| ((s - LOOK - start).max(0.0), (s + LOOK - start).min(len)));
            if lo > hi {
                continue;
            }
            let way = (b - a).normalize_or_zero();
            let along = (p - a).dot(way).clamp(lo, hi);
            let off = p.distance(a + way * along);
            if off < best.0 {
                best = (off, start + along);
            }
        }
        best.1
    }
}

/// One tick of the head's place on the route. `head` is its middle, `runner`
/// theirs, `reach` its middle to its face, `rested` seconds since its last
/// bite.
pub(super) fn advance(route: &Route, head: f32, runner: f32, reach: f32, rested: Option<f32>, dt: f32) -> f32 {
    let end = route.length();
    let down = |s: f32| route.at(s).1.y.abs() > 0.7;
    let pace = if down(head) {
        PACE_DOWN
    } else if head > end - LAST_STRETCH {
        PACE_LAST
    } else {
        PACE_ACROSS
    };
    let pace = if rested.is_some() { pace * REST_PACE } else { pace };
    let behind = runner - head - reach;
    let far = if down(runner) { FAR_DOWN } else { FAR };
    let pace = if behind > far { CATCH_UP.max(pace) } else { pace };
    // Its face comes up to the runner and no farther: its jaws are what hurts,
    // and a runner past them would be safe inside its head.
    (head + pace * dt).min((runner - reach).max(head)).min(end)
}

/// Horizontal catches lift a body over a sill; a fall continues down the shaft.
pub(super) fn escape_launch(forward: Vec2) -> Vec2 {
    if forward.x.abs() > 0.2 {
        Vec2::new(forward.x.signum(), -0.5).normalize()
    } else {
        Vec2::new(0.0, if forward.y < 0.0 { -1.0 } else { 1.0 })
    }
}
