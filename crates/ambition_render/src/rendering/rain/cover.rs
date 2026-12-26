//! What falling rain meets.

use bevy::prelude::*;

/// What a drop comes down on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lands {
    Ground,
    Roof,
    Water,
    Body,
}

/// Under a thin ledge it is dry for this far. The picture is flat and the
/// place is not: a ledge is only so deep, so the rain that comes past its
/// front and its back is seen again lower down. The street under a high
/// viaduct is in the rain, and who stands below an awning is not.
const LEE: f32 = 100.0;
/// Ground at least this thick is rock, and all that is under it is dry.
const ROCK: f32 = 72.0;

/// One thing in the way of a lane, from its top to where rain is seen again.
#[derive(Clone, Copy, Debug)]
struct Stop {
    top: f32,
    bottom: f32,
    dry_to: f32,
    what: Lands,
    face: f32,
}

/// Where a drop comes down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Landing {
    pub y: f32,
    pub what: Lands,
    /// How far down the face of a roof the drops of this lane are spread: the
    /// tiles slope toward the viewer.
    pub face: f32,
}

/// For each lane of falling rain, the things that it meets. World space, +y
/// down.
///
/// Rain falls along parallel lines. A lane is a band of those lines, named by
/// where it is at y 0. The cover is built again each frame from what is in
/// the view and over it: it is right for a wall that broke and for each wind,
/// and nothing is kept.
#[derive(Clone, Debug)]
pub struct Cover {
    first: f32,
    lane: f32,
    slant: f32,
    lanes: Vec<Vec<Stop>>,
}

impl Cover {
    /// Open sky over `field`, in lanes `lane` wide, for rain that goes `slant`
    /// to the side for each unit down.
    pub fn over(field: Rect, lane: f32, slant: f32) -> Self {
        let ends = [field.min.y, field.max.y].map(|y| slant * y);
        let first = field.min.x - ends[0].max(ends[1]);
        let last = field.max.x - ends[0].min(ends[1]);
        // The lanes stay where they are in the world when the view moves.
        let first = (first / lane).floor() * lane;
        Self { first, lane, slant, lanes: vec![Vec::new(); ((last - first) / lane).ceil().max(1.0) as usize] }
    }

    fn along(&self, p: Vec2) -> f32 {
        (p.x - self.slant * p.y - self.first) / self.lane
    }

    /// The lanes whose middle is between two places along.
    fn between(&self, a: f32, b: f32) -> std::ops::Range<usize> {
        let place = |along: f32| (along + 0.5).floor().clamp(0.0, self.lanes.len() as f32) as usize;
        place(a.min(b))..place(a.max(b))
    }

    /// Rain ends on the line from `a` to `b`. Under a roof it is dry.
    pub fn add_line(&mut self, a: Vec2, b: Vec2, what: Lands) {
        self.add_roof(a, b, what, 0.0);
    }

    /// Rain ends on the top of a body, and goes on under its feet.
    pub fn add_body(&mut self, min: Vec2, max: Vec2) {
        self.add_top(min, Vec2::new(max.x, min.y), Lands::Body, 0.0, max.y - min.y);
    }

    /// [`Self::add_line`], for the top of a roof whose tiles go down for `face`.
    pub fn add_roof(&mut self, a: Vec2, b: Vec2, what: Lands, face: f32) {
        let dry = if what == Lands::Ground { LEE } else { f32::INFINITY };
        self.add_top(a, b, what, face, dry);
    }

    fn add_top(&mut self, a: Vec2, b: Vec2, what: Lands, face: f32, dry: f32) {
        let (from, to) = (self.along(a), self.along(b));
        for lane in self.between(from, to) {
            let y = a.y + (b.y - a.y) * (lane as f32 + 0.5 - from) / (to - from);
            self.lanes[lane].push(Stop { top: y, bottom: y, dry_to: y + dry, what, face });
        }
    }

    /// Rain ends on a box, where it comes to it.
    pub fn add_box(&mut self, min: Vec2, max: Vec2, what: Lands) {
        let corners = [min, max, Vec2::new(min.x, max.y), Vec2::new(max.x, min.y)].map(|corner| self.along(corner));
        let (from, to) = corners.iter().fold((f32::MAX, f32::MIN), |(from, to), along| (from.min(*along), to.max(*along)));
        for lane in self.between(from, to) {
            let (mut top, mut bottom) = (min.y, max.y);
            if self.slant.abs() > 1e-4 {
                let at_zero = self.first + (lane as f32 + 0.5) * self.lane;
                let sides = [(min.x - at_zero) / self.slant, (max.x - at_zero) / self.slant];
                top = top.max(sides[0].min(sides[1]));
                bottom = bottom.min(sides[0].max(sides[1]));
            }
            if top <= bottom {
                let dry_to = if what == Lands::Ground { bottom + LEE } else { f32::INFINITY };
                self.lanes[lane].push(Stop { top, bottom, dry_to, what, face: 0.0 });
            }
        }
    }

    /// Join what touches, when everything is in: rows of ground are one rock.
    pub fn settle(&mut self) {
        for lane in &mut self.lanes {
            lane.sort_by(|a, b| a.top.total_cmp(&b.top));
            let mut joined: Vec<Stop> = Vec::with_capacity(lane.len());
            for stop in lane.drain(..) {
                match joined.last_mut() {
                    Some(over) if stop.top <= over.bottom + 1.0 && stop.what == Lands::Ground && over.what == Lands::Ground => {
                        over.bottom = over.bottom.max(stop.bottom);
                        over.dry_to = over.dry_to.max(stop.dry_to);
                    }
                    // It is in the dry part of what is over it.
                    Some(over) if stop.top < over.dry_to => {
                        over.dry_to = over.dry_to.max(stop.dry_to);
                    }
                    _ => joined.push(stop),
                }
                if let Some(last) = joined.last_mut() {
                    if last.what == Lands::Ground && last.bottom - last.top >= ROCK {
                        last.dry_to = f32::INFINITY;
                    }
                }
            }
            *lane = joined;
        }
    }

    /// What a drop that goes through `p` comes down on: the first thing at or
    /// under it, or the thing over it that it is in the lee of.
    pub fn under(&self, p: Vec2) -> Option<Landing> {
        let lane = self.along(p);
        let lane = (lane >= 0.0).then(|| self.lanes.get(lane as usize)).flatten()?;
        lane.iter().find(|stop| p.y < stop.dry_to || p.y <= stop.top)
            .map(|stop| Landing { y: stop.top, what: stop.what, face: stop.face })
    }

    /// Whether rain falls on `p`.
    pub fn open_at(&self, p: Vec2) -> bool {
        self.under(p).is_none_or(|land| land.y >= p.y)
    }

    /// Each two lanes side by side whose landings are one surface, as its
    /// piece from left to right.
    pub fn surface(&self) -> impl Iterator<Item = (Vec2, Vec2, Lands)> + '_ {
        let place = |lane: usize, y: f32| Vec2::new(self.first + (lane as f32 + 0.5) * self.lane + self.slant * y, y);
        self.lanes.windows(2).enumerate().flat_map(move |(lane, pair)| {
            pair[0].iter().filter_map(move |a| {
                let b = pair[1].iter().find(|b| b.what == a.what && (a.top - b.top).abs() < self.lane * 2.5)?;
                Some((place(lane, a.top), place(lane + 1, b.top), a.what))
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIELD: Rect = Rect { min: Vec2::ZERO, max: Vec2::new(800.0, 400.0) };

    /// Under a ledge it is dry, the wind moves the dry part to its lee, and
    /// far under it the rain is seen again.
    #[test]
    fn a_ledge_stops_the_rain_for_a_while() {
        for (slant, dry, wet) in [(0.0, 400.0, 520.0), (0.5, 470.0, 360.0), (-0.5, 330.0, 440.0)] {
            let mut cover = Cover::over(FIELD, 8.0, slant);
            cover.add_line(Vec2::new(0.0, 390.0), Vec2::new(800.0, 390.0), Lands::Ground);
            cover.add_line(Vec2::new(350.0, 100.0), Vec2::new(450.0, 100.0), Lands::Ground);
            cover.settle();
            assert!(!cover.open_at(Vec2::new(dry, 180.0)), "{slant}");
            assert!(cover.open_at(Vec2::new(wet, 180.0)), "{slant}");
            assert!(cover.open_at(Vec2::new(400.0, 90.0)), "over the ledge it rains");
            assert!(cover.open_at(Vec2::new(400.0, 320.0)), "far under the ledge it rains");
            let mut street = Cover::over(FIELD, 8.0, slant);
            street.add_line(Vec2::new(0.0, 390.0), Vec2::new(800.0, 390.0), Lands::Ground);
            street.add_body(Vec2::new(380.0, 330.0), Vec2::new(420.0, 390.0));
            street.settle();
            assert_eq!(street.under(Vec2::new(400.0, 340.0)).map(|land| land.what), Some(Lands::Body), "it ends on a head");
            assert_eq!(cover.under(Vec2::new(400.0, 320.0)), Some(Landing { y: 390.0, what: Lands::Ground, face: 0.0 }));
        }
    }

    /// Under a roof, and under rows of ground that make a rock, it is dry all
    /// the way down, also when they are over the view.
    #[test]
    fn it_is_dry_under_a_roof_and_in_a_cave() {
        let mut roof = Cover::over(FIELD, 8.0, 0.2);
        roof.add_line(Vec2::new(-500.0, -300.0), Vec2::new(900.0, -300.0), Lands::Roof);
        let mut cave = Cover::over(FIELD, 8.0, 0.2);
        for row in 0..6 {
            let top = -400.0 + 16.0 * row as f32;
            cave.add_box(Vec2::new(-500.0, top), Vec2::new(900.0, top + 16.0), Lands::Ground);
        }
        for mut cover in [roof, cave] {
            cover.settle();
            assert!([0.0, 300.0, 790.0].into_iter().all(|x| !cover.open_at(Vec2::new(x, 200.0))));
        }
    }

    /// The lanes of a slope end on the slope.
    #[test]
    fn rain_ends_on_a_slope() {
        let mut cover = Cover::over(FIELD, 8.0, 0.1);
        cover.add_line(Vec2::new(100.0, 300.0), Vec2::new(500.0, 100.0), Lands::Roof);
        cover.settle();
        for (a, b, _) in cover.surface() {
            for p in [a, b] {
                assert!((p.y - (300.0 - (p.x - 100.0) * 0.5)).abs() < 0.1, "{p}");
            }
        }
        assert!(cover.surface().count() > 40);
    }
}
