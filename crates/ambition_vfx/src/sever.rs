//! The cuts a severable source (a sign) has taken, and where the next one
//! goes.
//!
//! One law for the simulation, which keeps the cuts and decides whether the
//! source still stands, and for the renderer, which draws what stands and
//! detaches each slice. Everything is in room coordinates, y down.

use ambition_geometry::{self as ae, AabbExt};
use bevy::math::Vec2;

/// The most cuts a source takes before it is broken for good.
pub const MAX_SEVER_CUTS: usize = 4;
/// A source still stands after a cut while at least this fraction of its
/// area stands. Below it the source is broken: what is left is a stump, not
/// a sign.
pub const STANDING_FRACTION: f32 = 0.3;
/// A cut that would take less than this fraction of what stands is moved
/// toward the root until it takes [`SMALLEST_CUT_TAKES`]: a hit always takes
/// something you can see.
const SMALLEST_CUT: f32 = 0.12;
const SMALLEST_CUT_TAKES: f32 = 0.22;

/// One cut: a line through `point`, and the unit normal `keep` toward the
/// side that stays (the root's side).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SeverLine {
    pub point: Vec2,
    pub keep: Vec2,
}

impl SeverLine {
    /// Signed distance of `p` into the kept side.
    pub fn depth(&self, p: Vec2) -> f32 {
        (p - self.point).dot(self.keep)
    }
}

/// The cuts a source has taken, oldest first.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct SeverCuts {
    lines: [Option<SeverLine>; MAX_SEVER_CUTS],
}

impl SeverCuts {
    pub fn lines(&self) -> impl Iterator<Item = SeverLine> + '_ {
        self.lines.iter().flatten().copied()
    }

    pub fn len(&self) -> usize {
        self.lines.iter().flatten().count()
    }

    pub fn is_empty(&self) -> bool {
        self.lines[0].is_none()
    }

    pub fn is_full(&self) -> bool {
        self.len() == MAX_SEVER_CUTS
    }

    /// These cuts and one more, or `None` when there is no room for it.
    pub fn with(mut self, line: SeverLine) -> Option<Self> {
        let slot = self.lines.iter_mut().find(|slot| slot.is_none())?;
        *slot = Some(line);
        Some(self)
    }

    /// What stands of `whole`: the box clipped by every cut.
    pub fn region(&self, whole: ae::Aabb) -> Vec<Vec2> {
        self.lines().fold(rect(whole), |region, line| clip(&region, line))
    }

    /// The box of what stands, for hits: a blow where the cut-off part was
    /// meets nothing.
    pub fn standing_bounds(&self, whole: ae::Aabb) -> Option<ae::Aabb> {
        if self.is_empty() {
            return Some(whole);
        }
        bounds(&self.region(whole))
    }
}

/// The next cut of a source by a blade, and whether the source still stands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SeverStage {
    /// The cuts before this one.
    pub before: SeverCuts,
    pub line: SeverLine,
    /// The source still stands after the cut. When false it is broken: the
    /// cut leaves a stump.
    pub stands: bool,
}

impl SeverStage {
    pub fn after(&self) -> SeverCuts {
        self.before.with(self.line).unwrap_or(self.before)
    }
}

/// Where a source's picture has ink, as rectangles in its box (0 to 1 across
/// and down): a sign is its board and its post. What stands is weighed by
/// ink, so cutting a sign's board off leaves a post, not "half the box".
#[derive(Clone, Debug, PartialEq, Default)]
pub struct SeverInk {
    pub parts: Vec<[Vec2; 2]>,
}

impl SeverInk {
    /// A signpost: a board across the top down to the post's top, and the
    /// post from there to its foot.
    pub fn signpost(post_left: f32, post_right: f32, post_top: f32, post_foot: f32) -> Self {
        Self { parts: vec![
            [Vec2::ZERO, Vec2::new(1.0, post_top)],
            [Vec2::new(post_left, post_top), Vec2::new(post_right, post_foot)],
        ] }
    }

    fn weigh(&self, polygon: &[Vec2], whole: ae::Aabb) -> f32 {
        if self.parts.is_empty() {
            return area(polygon);
        }
        let size = whole.max - whole.min;
        self.parts.iter().map(|[min, max]| {
            let (min, max) = (whole.min + *min * size, whole.min + *max * size);
            let inside = [
                SeverLine { point: min, keep: Vec2::X }, SeverLine { point: min, keep: Vec2::Y },
                SeverLine { point: max, keep: Vec2::NEG_X }, SeverLine { point: max, keep: Vec2::NEG_Y },
            ].into_iter().fold(polygon.to_vec(), |part, line| clip(&part, line));
            area(&inside)
        }).sum()
    }
}

/// Where a blade that met the source at `contact`, travelling `travel`, cuts
/// it. The cut runs along the blade's travel, so a level swing shaves the
/// source and a chop splits it, and keeps the side of `root` (where the
/// source stands on the ground). `ink` weighs what stands.
pub fn next_stage(
    before: SeverCuts, whole: ae::Aabb, ink: &SeverInk, root: Vec2, contact: Vec2, travel: Vec2,
) -> SeverStage {
    let along = travel.try_normalize().unwrap_or(Vec2::X);
    let mut keep = along.perp();
    if (root - contact).dot(keep) < 0.0 {
        keep = -keep;
    }
    let standing = before.region(whole);
    let standing_area = ink.weigh(&standing, whole);
    let mut line = SeverLine { point: clamp_into(contact, &standing), keep };
    let takes = |line: SeverLine| standing_area - ink.weigh(&clip(&standing, line), whole);
    if standing_area > 0.0 && takes(line) < SMALLEST_CUT * standing_area {
        // Slide the cut toward the root until it takes enough.
        let reach = standing.iter().map(|p| line.depth(*p)).fold(0.0_f32, f32::max);
        let (mut low, mut high) = (0.0_f32, reach);
        for _ in 0..24 {
            let mid = 0.5 * (low + high);
            let moved = SeverLine { point: line.point + keep * mid, keep };
            if takes(moved) < SMALLEST_CUT_TAKES * standing_area { low = mid } else { high = mid }
        }
        line.point += keep * high;
    }
    let left = ink.weigh(&clip(&standing, line), whole);
    let whole_area = ink.weigh(&rect(whole), whole);
    let stands = !before.with(line).is_none_or(|after| after.is_full())
        && whole_area > 0.0
        && left >= STANDING_FRACTION * whole_area;
    SeverStage { before, line, stands }
}

fn rect(aabb: ae::Aabb) -> Vec<Vec2> {
    vec![aabb.min, Vec2::new(aabb.max.x, aabb.min.y), aabb.max, Vec2::new(aabb.min.x, aabb.max.y)]
}

/// The part of the convex `polygon` on the kept side of `line`.
pub fn clip(polygon: &[Vec2], line: SeverLine) -> Vec<Vec2> {
    let mut out = Vec::with_capacity(polygon.len() + 1);
    for (i, &a) in polygon.iter().enumerate() {
        let b = polygon[(i + 1) % polygon.len()];
        let (da, db) = (line.depth(a), line.depth(b));
        if da >= 0.0 {
            out.push(a);
        }
        if (da >= 0.0) != (db >= 0.0) {
            out.push(a + (b - a) * (da / (da - db)));
        }
    }
    out
}

pub fn area(polygon: &[Vec2]) -> f32 {
    let twice: f32 = (0..polygon.len())
        .map(|i| polygon[i].perp_dot(polygon[(i + 1) % polygon.len()]))
        .sum();
    0.5 * twice.abs()
}

fn bounds(polygon: &[Vec2]) -> Option<ae::Aabb> {
    let first = *polygon.first()?;
    let (min, max) = polygon.iter().fold((first, first), |(min, max), p| (min.min(*p), max.max(*p)));
    Some(ae::Aabb::new((min + max) * 0.5, (max - min) * 0.5))
}

fn clamp_into(point: Vec2, polygon: &[Vec2]) -> Vec2 {
    bounds(polygon).map_or(point, |b| point.clamp(b.min, b.max))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An 80 by 84 sign standing on its root at the bottom middle.
    fn sign() -> (ae::Aabb, Vec2) {
        let whole = ae::Aabb::new(Vec2::new(40.0, 42.0), Vec2::new(40.0, 42.0));
        (whole, Vec2::new(40.0, 84.0))
    }

    #[test]
    fn a_level_swing_high_on_a_sign_shaves_it_and_it_still_stands() {
        let (whole, root) = sign();
        let stage = next_stage(SeverCuts::default(), whole, &SeverInk::default(), root, Vec2::new(40.0, 20.0), Vec2::X);
        assert!(stage.stands);
        let left = area(&stage.after().region(whole)) / (80.0 * 84.0);
        assert!((0.7..0.8).contains(&left), "the top fifth or so is gone: {left}");
        assert!(stage.line.keep.dot(Vec2::Y) > 0.99, "the root's side stays");
    }

    #[test]
    fn a_chop_splits_a_sign_along_its_height() {
        let (whole, root) = sign();
        let stage = next_stage(SeverCuts::default(), whole, &SeverInk::default(), root, Vec2::new(15.0, 30.0), Vec2::Y);
        assert!(stage.line.keep.dot(Vec2::X).abs() > 0.99, "a vertical line");
        assert!(stage.line.keep.x > 0.0, "the left part goes, the root's part stays");
        assert!(stage.stands);
    }

    #[test]
    fn a_cut_near_the_ground_leaves_a_stump_and_breaks_it() {
        let (whole, root) = sign();
        let stage = next_stage(SeverCuts::default(), whole, &SeverInk::default(), root, Vec2::new(40.0, 72.0), Vec2::X);
        assert!(!stage.stands);
    }

    #[test]
    fn repeated_cuts_end_in_a_break_and_never_overflow() {
        let (whole, root) = sign();
        let mut cuts = SeverCuts::default();
        let mut broke = false;
        for (contact, travel) in [
            (Vec2::new(40.0, 10.0), Vec2::X), (Vec2::new(70.0, 30.0), Vec2::Y),
            (Vec2::new(10.0, 30.0), Vec2::Y), (Vec2::new(40.0, 30.0), Vec2::X), (Vec2::new(40.0, 50.0), Vec2::X),
        ] {
            let stage = next_stage(cuts, whole, &SeverInk::default(), root, contact, travel);
            if !stage.stands {
                broke = true;
                break;
            }
            cuts = stage.after();
        }
        assert!(broke, "the sign is broken before it runs out of cuts");
        assert!(cuts.len() < MAX_SEVER_CUTS);
    }

    #[test]
    fn a_grazing_cut_is_moved_in_until_it_takes_something() {
        let (whole, root) = sign();
        let stage = next_stage(SeverCuts::default(), whole, &SeverInk::default(), root, Vec2::new(40.0, 0.5), Vec2::X);
        let taken = 1.0 - area(&stage.after().region(whole)) / (80.0 * 84.0);
        assert!(taken > 0.18, "took {taken}");
    }

    /// The tasting sign's own post: cutting the post below its board leaves
    /// the post alone, which is a stump, though half the box is below the cut.
    #[test]
    fn a_signpost_cut_below_its_board_is_broken_and_one_shaved_high_stands() {
        let (whole, root) = sign();
        let ink = SeverInk::signpost(0.45, 0.575, 0.476, 1.0);
        let low = next_stage(SeverCuts::default(), whole, &ink, root, Vec2::new(46.0, 47.0), Vec2::X);
        assert!(!low.stands, "a post is not a sign");
        let high = next_stage(SeverCuts::default(), whole, &ink, root, Vec2::new(46.0, 12.0), Vec2::X);
        assert!(high.stands, "the board's top is shaved and the sign stands");
        let chop = next_stage(SeverCuts::default(), whole, &ink, root, Vec2::new(12.0, 20.0), Vec2::Y);
        assert!(chop.stands, "the board's end is split off");
    }

    #[test]
    fn hits_meet_only_what_stands() {
        let (whole, root) = sign();
        let cuts = next_stage(SeverCuts::default(), whole, &SeverInk::default(), root, Vec2::new(40.0, 30.0), Vec2::X).after();
        let standing = cuts.standing_bounds(whole).unwrap();
        assert!(standing.min.y > 25.0 && (standing.max.y - 84.0).abs() < 1e-3);
    }
}
