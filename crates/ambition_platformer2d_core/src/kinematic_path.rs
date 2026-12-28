//! Declarative movement paths for moving platforms, spike balls, patrol
//! dummies, and scripted hazards.
//!
//! This is world/geometry vocabulary: a path is a list of `Vec2` waypoints
//! plus a speed and playback mode. It lives beside `World`/`Block`/
//! `SurfaceChain` in the engine because it carries spatial primitives and is
//! authored INPUT to the sim, not actor mind/behavior data.

use crate::Vec2;

/// Declarative movement path for moving platforms, spike balls, patrol dummies,
/// and later scripted boss hazards.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct KinematicPath {
    pub points: Vec<Vec2>,
    pub speed: f32,
    pub mode: KinematicPathMode,
    pub start_offset_seconds: f32,
    /// Where a prescribed mover waits on the way. Empty: it never stops.
    /// Only a mover that keeps a [`PathPhase`] honors them; a patrol walks
    /// from point to point by its own rule.
    #[serde(default)]
    pub stops: Vec<PathStop>,
}

/// A wait at one waypoint. The mover slows down into it and pulls away from
/// it at [`STOP_ACCELERATION`].
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PathStop {
    /// The index of the waypoint in [`KinematicPath::points`].
    pub point: usize,
    /// How long it stands there.
    pub seconds: f32,
}

/// How fast a mover gains and loses speed at a [`PathStop`], in px/s². A body
/// that stands on the mover keeps its feet.
pub const STOP_ACCELERATION: f64 = 160.0;

impl KinematicPath {
    pub fn line(a: Vec2, b: Vec2, speed: f32) -> Self {
        Self {
            points: vec![a, b],
            speed,
            mode: KinematicPathMode::PingPong,
            start_offset_seconds: 0.0,
            stops: Vec::new(),
        }
    }

    pub fn is_valid(&self) -> bool {
        self.points.len() >= 2 && self.speed > 0.0
    }
}

/// Resolve an authored path reference through the shared lookup rule.
/// References are trimmed and an empty reference names nothing. Authored path
/// keys are not normalized here, so malformed path definitions remain visible to
/// validation rather than being repaired during lookup.
pub fn resolve_kinematic_path<'a>(
    paths: &'a [(String, KinematicPath)],
    reference: &str,
) -> Option<&'a KinematicPath> {
    let reference = reference.trim();
    if reference.is_empty() {
        return None;
    }
    paths
        .iter()
        .find(|(key, _)| key == reference)
        .map(|(_, path)| path)
}

/// Playback style for a kinematic path.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum KinematicPathMode {
    Once,
    Loop,
    PingPong,
}

// ── PATH1: one prepared spatial path law ────────────────────────────────────

/// Why an authored path cannot be prepared.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PathFault {
    /// Fewer than two points.
    TooFewPoints,
    /// A point, the speed or the offset is not finite.
    NonFinite,
    /// The speed is not positive.
    Speed,
    /// The initial offset is negative.
    Offset,
    /// Every leg has zero length: nothing to travel along.
    ZeroLength,
    /// A stop names no waypoint, or its wait is negative or not finite.
    Stop,
}

impl std::fmt::Display for PathFault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::TooFewPoints => "a path needs at least two points",
            Self::NonFinite => "a point, the speed or the start offset is not finite",
            Self::Speed => "the speed must be positive",
            Self::Offset => "the start offset must not be negative",
            Self::ZeroLength => "every leg has zero length, so there is nothing to travel along",
            Self::Stop => "a stop must name a waypoint and wait for zero or more seconds",
        })
    }
}

/// An authored path prepared once: finite points with zero-length legs
/// removed, ordered cumulative distance (with `Loop`'s closing leg), and a
/// positive total. The one evaluator every path consumer shares; a consumer
/// keeps only a [`PathPhase`] continuation and its own authority.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PreparedPath {
    points: Vec<Vec2>,
    /// `cumulative[i]` is the distance from `points[0]` to `points[i]` along
    /// the route; `Loop` adds one entry for the closing leg back to `points[0]`.
    cumulative: Vec<f64>,
    speed: f32,
    mode: KinematicPathMode,
    start_offset_seconds: f32,
    /// How a route with stops turns its phase into distance. `None`: the
    /// phase is the distance.
    #[serde(default)]
    pace: Option<Pace>,
}

/// Where a prescribed mover is along its prepared path: its running time in
/// one cycle, counted as the distance that time is worth at the authored
/// speed. With no stops that is the distance travelled: `Once` holds
/// `[0, total]`, `Loop` `[0, total)`, and `PingPong` `[0, 2 * total)`
/// (outward, then back). A stop adds the time it costs, so the phase also says
/// how much of a wait is over. Position and direction follow from the phase,
/// so a restore needs nothing else.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PathPhase(pub f64);

/// A requested travel along a prepared path, proposed without mutation: from
/// `from`, `travel` units of unwrapped distance. The owner samples or cuts it
/// and commits the continuation and pose it accepts together.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PathInterval {
    pub from: PathPhase,
    pub travel: f64,
}

impl PreparedPath {
    pub fn prepare(path: &KinematicPath) -> Result<Self, PathFault> {
        if path.points.len() < 2 {
            return Err(PathFault::TooFewPoints);
        }
        if !path.speed.is_finite()
            || !path.start_offset_seconds.is_finite()
            || path.points.iter().any(|point| !point.is_finite())
        {
            return Err(PathFault::NonFinite);
        }
        if path.speed <= 0.0 {
            return Err(PathFault::Speed);
        }
        if path.start_offset_seconds < 0.0 {
            return Err(PathFault::Offset);
        }
        // Drop each point that repeats the one before it: a zero-length leg
        // consumes no distance, which is what let two coincident waypoints
        // spin a looping cursor forever. Revisits that are not adjacent stay:
        // a self-crossing route keeps its ordered occurrences.
        let mut points: Vec<Vec2> = Vec::with_capacity(path.points.len());
        for point in &path.points {
            if points.last() != Some(point) {
                points.push(*point);
            }
        }
        if path.mode == KinematicPathMode::Loop {
            while points.len() > 1 && points.last() == points.first() {
                points.pop();
            }
        }
        if points.len() < 2 {
            return Err(PathFault::ZeroLength);
        }
        let mut cumulative = Vec::with_capacity(points.len() + 1);
        let mut total = 0.0_f64;
        cumulative.push(0.0);
        let closing = (path.mode == KinematicPathMode::Loop).then(|| (points[points.len() - 1], points[0]));
        for (a, b) in points.windows(2).map(|pair| (pair[0], pair[1])).chain(closing) {
            total += (b.as_dvec2() - a.as_dvec2()).length();
            cumulative.push(total);
        }
        if !(total.is_finite() && total > 0.0) {
            return Err(PathFault::ZeroLength);
        }
        let mut prepared = Self {
            points,
            cumulative,
            speed: path.speed,
            mode: path.mode,
            start_offset_seconds: path.start_offset_seconds,
            pace: None,
        };
        prepared.pace = prepared.pace_for(path)?;
        Ok(prepared)
    }

    /// The pace of `path`'s stops along this route.
    fn pace_for(&self, path: &KinematicPath) -> Result<Option<Pace>, PathFault> {
        let total = self.length();
        let mut halts: Vec<(f64, f64)> = Vec::with_capacity(path.stops.len());
        for stop in &path.stops {
            let place = *path.points.get(stop.point).ok_or(PathFault::Stop)?;
            if !(stop.seconds.is_finite() && stop.seconds >= 0.0) {
                return Err(PathFault::Stop);
            }
            // Repeated points were dropped, so find the kept one: as many
            // changes of point lie before it as before the authored one.
            let kept = path.points[..=stop.point].windows(2).filter(|pair| pair[0] != pair[1]).count();
            // A loop that spells its closing point again closes on point 0.
            let at = if kept < self.points.len() { self.cumulative[kept] } else { 0.0 };
            debug_assert!(self.points.get(kept).is_none_or(|point| *point == place));
            halts.push((at, f64::from(stop.seconds)));
        }
        if halts.is_empty() {
            return Ok(None);
        }
        if self.mode == KinematicPathMode::PingPong {
            // Each stop on the way out is a stop on the way back. An end is
            // passed once in a cycle.
            let back: Vec<_> =
                halts.iter().filter(|(at, _)| *at > 0.0 && *at < total).map(|(at, wait)| (2.0 * total - at, *wait)).collect();
            halts.extend(back);
        }
        halts.sort_by(|a, b| a.0.total_cmp(&b.0));
        // Two waits at one place are one stop.
        halts.dedup_by(|next, kept| next.0 == kept.0 && { kept.1 += next.1; true });
        let speed = f64::from(self.speed);
        Ok(Some(match self.mode {
            KinematicPathMode::Once => Pace::through(&halts, total, speed),
            KinematicPathMode::PingPong => Pace::round(&halts, 2.0 * total, speed),
            KinematicPathMode::Loop => Pace::round(&halts, total, speed),
        }))
    }

    pub fn speed(&self) -> f32 {
        self.speed
    }
    pub fn mode(&self) -> KinematicPathMode {
        self.mode
    }
    /// The prepared waypoints (zero-length legs removed).
    pub fn points(&self) -> &[Vec2] {
        &self.points
    }
    /// Length of the route once through (with `Loop`'s closing leg).
    pub fn length(&self) -> f64 {
        *self.cumulative.last().expect("a prepared path has a leg")
    }
    /// Distance of one cycle of the mode: `PingPong` goes out and back.
    fn round_trip(&self) -> f64 {
        match self.mode {
            KinematicPathMode::PingPong => 2.0 * self.length(),
            _ => self.length(),
        }
    }
    /// The phase of one whole cycle: its distance, and what its stops cost.
    fn cycle(&self) -> f64 {
        self.pace.as_ref().map_or_else(|| self.round_trip(), |pace| pace.seconds * f64::from(self.speed))
    }
    /// The distance into one cycle that `phase` has reached.
    fn travelled(&self, phase: PathPhase) -> f64 {
        self.pace.as_ref().map_or(phase.0, |pace| pace.distance(phase.0 / f64::from(self.speed)))
    }

    /// Reduce unwrapped distance to the phase it lands on. Work is constant
    /// in the number of laps: one remainder, never a walk lap by lap.
    fn reduce(&self, distance: f64) -> PathPhase {
        match self.mode {
            KinematicPathMode::Once => PathPhase(distance.clamp(0.0, self.cycle())),
            _ => {
                let phase = distance.rem_euclid(self.cycle());
                // `rem_euclid` can round up to the modulus itself.
                PathPhase(if phase >= self.cycle() { 0.0 } else { phase })
            }
        }
    }

    /// The phase `seconds` after the seed, as a loop that never stopped
    /// would have it (a timetable).
    pub fn phase_after(&self, seconds: f64) -> PathPhase {
        self.reduce((f64::from(self.start_offset_seconds) + seconds) * f64::from(self.speed))
    }

    /// The phase `seconds` after `from`, on a path that nothing holds.
    pub fn phase_from(&self, from: PathPhase, seconds: f64) -> PathPhase {
        self.reduce(from.0 + seconds * f64::from(self.speed))
    }

    /// The seconds until a mover at `phase` that nothing holds is next at the
    /// first point: a whole cycle at most. A route that ends does not come back.
    pub fn seconds_to_the_start(&self, phase: PathPhase) -> f64 {
        if self.mode == KinematicPathMode::Once {
            return f64::INFINITY;
        }
        (self.cycle() - phase.0) / f64::from(self.speed)
    }

    /// Does a mover at `phase` stand at the first point, in the wait it has
    /// there? Never true of a route that has no wait at its first point.
    pub fn stands_at_the_start(&self, phase: PathPhase) -> bool {
        phase.0 < self.pace.as_ref().map_or(0.0, Pace::first_wait) * f64::from(self.speed)
    }

    /// The phase that a mover at `phase` takes to come back to its timetable,
    /// when it is not on it: it stands at the first point until the timetable
    /// stands there too, `seconds` after the seed, and they leave together.
    /// `None` under way, and on time.
    pub fn rejoined(&self, phase: PathPhase, seconds: f64) -> Option<PathPhase> {
        if !self.stands_at_the_start(phase) {
            return None;
        }
        let due = self.phase_after(seconds);
        let apart = (due.0 - phase.0).abs();
        if apart.min(self.cycle() - apart) <= f64::from(self.speed) * 0.5 {
            return None;
        }
        Some(if self.stands_at_the_start(due) { due } else { PathPhase(0.0) })
    }

    /// The phase a NEW prescribed mover starts at: its authored offset in
    /// seconds of travel, reduced under the mode. Initial placement, not travel
    /// before the object existed; a restore keeps its own phase and never
    /// applies the offset again.
    pub fn seed(&self) -> PathPhase {
        self.reduce(f64::from(self.start_offset_seconds) * f64::from(self.speed))
    }

    /// Propose `dt` seconds of travel from `from` without moving anything.
    /// `None` for a nonpositive or nonfinite `dt`.
    pub fn propose(&self, from: PathPhase, dt: f32) -> Option<PathInterval> {
        if !(dt.is_finite() && dt > 0.0) {
            return None;
        }
        let travel = f64::from(self.speed) * f64::from(dt);
        travel.is_finite().then_some(PathInterval { from, travel })
    }

    /// Has a mover at `phase` that nothing holds stood here for `seconds`?
    pub fn stood_for(&self, phase: PathPhase, seconds: f64) -> bool {
        self.travelled(self.phase_from(phase, -seconds)) == self.travelled(phase)
    }

    /// Where `phase` is on the route.
    pub fn position(&self, phase: PathPhase) -> Vec2 {
        let travelled = self.travelled(phase);
        let along = match self.mode {
            KinematicPathMode::PingPong if travelled > self.length() => self.round_trip() - travelled,
            _ => travelled,
        }
        .clamp(0.0, self.length());
        let leg = self.leg_at(along);
        let (a, b) = (self.points[leg], self.points[(leg + 1) % self.points.len()]);
        let span = self.cumulative[leg + 1] - self.cumulative[leg];
        let t = if span > 0.0 { (along - self.cumulative[leg]) / span } else { 0.0 };
        (a.as_dvec2() + (b.as_dvec2() - a.as_dvec2()) * t).as_vec2()
    }

    /// The leg whose span holds `along`: binary search, not a walk.
    fn leg_at(&self, along: f64) -> usize {
        match self.cumulative.binary_search_by(|d| d.total_cmp(&along)) {
            Ok(index) => index.min(self.cumulative.len() - 2),
            Err(index) => index.saturating_sub(1).min(self.cumulative.len() - 2),
        }
    }

    /// The way the mover goes from `phase`, of length one. At a stop it is
    /// the way it leaves by.
    pub fn heading(&self, phase: PathPhase) -> Vec2 {
        // A little further on: a mover that waits at a turn has turned.
        self.way_at(self.travelled(phase) + 0.5)
    }

    /// The way a mover at `phase` came by. It is [`Self::heading`], but at a turn.
    pub fn arrival(&self, phase: PathPhase) -> Vec2 {
        self.way_at(self.travelled(phase) - 0.5)
    }

    /// The leg that a mover at `phase` is on, by the point where it begins. At
    /// a stop it is the leg that it came by, or with `leaves` the one that it
    /// leaves by.
    pub fn leg(&self, phase: PathPhase, leaves: bool) -> usize {
        let mut ahead = self.travelled(phase) + if leaves { 0.5 } else { -0.5 };
        if self.mode != KinematicPathMode::Once {
            ahead = ahead.rem_euclid(self.round_trip());
        }
        let back = self.mode == KinematicPathMode::PingPong && ahead > self.length();
        self.leg_at(if back { self.round_trip() - ahead } else { ahead }) + usize::from(back)
    }

    fn way_at(&self, mut ahead: f64) -> Vec2 {
        if self.mode != KinematicPathMode::Once {
            ahead = ahead.rem_euclid(self.round_trip());
        }
        let back = self.mode == KinematicPathMode::PingPong && ahead > self.length();
        let leg = self.leg_at(if back { self.round_trip() - ahead } else { ahead });
        let way = (self.points[(leg + 1) % self.points.len()] - self.points[leg]).normalize_or_zero();
        if back { -way } else { way }
    }

    /// Each time in the next cycle that a mover at `phase`, which nothing holds,
    /// leaves a stop. A route with no stops has none.
    pub fn departures(&self, phase: PathPhase) -> impl Iterator<Item = PathDeparture> + '_ {
        let now = phase.0 / f64::from(self.speed);
        self.pace.iter().flat_map(move |pace| {
            pace.waits().map(move |(from, leaves)| {
                let place = PathPhase(from * f64::from(self.speed));
                PathDeparture {
                    place: self.position(place),
                    way: self.heading(place),
                    seconds: (leaves - now).rem_euclid(pace.seconds),
                }
            })
        })
    }

    /// Playback direction at `phase`: `-1` on a ping-pong's way back, else `+1`.
    pub fn direction(&self, phase: PathPhase) -> i32 {
        if self.mode == KinematicPathMode::PingPong && self.travelled(phase) > self.length() { -1 } else { 1 }
    }
}

/// A mover leaves a stop: from where, which way (of length one), and in how
/// many seconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PathDeparture {
    pub place: Vec2,
    pub way: Vec2,
    pub seconds: f64,
}

/// The distance a mover with stops has travelled at each second of one cycle:
/// parts of constant acceleration, in order.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
struct Pace {
    parts: Vec<PacePart>,
    seconds: f64,
}

/// From second `at`, distance `from + speed * t + accel * t² / 2`.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
struct PacePart {
    at: f64,
    from: f64,
    speed: f64,
    accel: f64,
}

impl Pace {
    /// A route that ends: at full speed from 0 to `total`, but for `halts`
    /// (distance, seconds), which are in order.
    fn through(halts: &[(f64, f64)], total: f64, speed: f64) -> Self {
        let mut pace = Self { parts: Vec::new(), seconds: 0.0 };
        let (mut from, mut rolling) = (0.0, true);
        for &(at, wait) in halts {
            pace.run(from, at, speed, rolling, false);
            pace.wait(at, wait);
            (from, rolling) = (at, false);
        }
        pace.run(from, total, speed, rolling, true);
        pace
    }

    /// A route that comes round every `cycle`. The parts begin at distance 0,
    /// which can be in the middle of a run, so the first run is cut there.
    fn round(halts: &[(f64, f64)], cycle: f64, speed: f64) -> Self {
        let mut turn = Self { parts: Vec::new(), seconds: 0.0 };
        for (index, &(at, wait)) in halts.iter().enumerate() {
            let next = halts.get(index + 1).map_or(halts[0].0 + cycle, |next| next.0);
            turn.wait(at, wait);
            turn.run(at, next, speed, false, false);
        }
        // `turn` runs from the first stop to its next arrival there. Its parts
        // from distance `cycle` on come first in a cycle that begins at 0.
        let split = turn.second_at(cycle);
        let mut parts: Vec<PacePart> = Vec::with_capacity(turn.parts.len() + 1);
        for (index, part) in turn.parts.iter().enumerate() {
            let end = turn.parts.get(index + 1).map_or(turn.seconds, |next| next.at);
            if end > split {
                let t = (split - part.at).max(0.0);
                parts.push(PacePart {
                    at: part.at + t - split,
                    from: part.after(t) - cycle,
                    speed: part.speed + part.accel * t,
                    accel: part.accel,
                });
            }
        }
        let lead = turn.seconds - split;
        parts.extend(
            turn.parts.iter().filter(|part| part.at < split).map(|part| PacePart { at: part.at + lead, ..*part }),
        );
        Self { parts, seconds: turn.seconds }
    }

    /// The seconds from the start of a cycle that the mover stands at distance 0.
    fn first_wait(&self) -> f64 {
        match self.parts.first() {
            Some(part) if part.from == 0.0 && part.speed == 0.0 && part.accel == 0.0 => {
                self.parts.get(1).map_or(self.seconds, |next| next.at)
            }
            _ => 0.0,
        }
    }

    /// When each wait begins and ends, in seconds of the cycle.
    fn waits(&self) -> impl Iterator<Item = (f64, f64)> + '_ {
        self.parts.iter().enumerate().filter(|(_, part)| part.speed == 0.0 && part.accel == 0.0).map(|(index, part)| {
            (part.at, self.parts.get(index + 1).map_or(self.seconds, |next| next.at))
        })
    }

    fn push(&mut self, from: f64, speed: f64, accel: f64, seconds: f64) {
        if seconds > 0.0 {
            self.parts.push(PacePart { at: self.seconds, from, speed, accel });
            self.seconds += seconds;
        }
    }

    fn wait(&mut self, at: f64, seconds: f64) {
        self.push(at, 0.0, 0.0, seconds);
    }

    /// Travel from `from` to `to`, from full speed or from rest, and to full
    /// speed or to rest. A run too short for full speed turns to braking at
    /// the speed it has.
    fn run(&mut self, from: f64, to: f64, speed: f64, rolling_out: bool, rolling_in: bool) {
        let length = to - from;
        if length <= 0.0 {
            return;
        }
        let a = STOP_ACCELERATION;
        let ends = f64::from(u8::from(!rolling_out)) + f64::from(u8::from(!rolling_in));
        // Full speed costs `speed² / 2a` at each end at rest.
        if ends * speed * speed / (2.0 * a) <= length {
            let ramp = speed * speed / (2.0 * a);
            let (up, down) = (if rolling_out { 0.0 } else { ramp }, if rolling_in { 0.0 } else { ramp });
            self.push(from, 0.0, a, if rolling_out { 0.0 } else { speed / a });
            self.push(from + up, speed, 0.0, (length - up - down) / speed);
            self.push(to - down, speed, -a, if rolling_in { 0.0 } else { speed / a });
            return;
        }
        match (rolling_out, rolling_in) {
            // From rest to rest: half up, half down.
            (false, false) => {
                let peak = (a * length).sqrt();
                self.push(from, 0.0, a, peak / a);
                self.push(from + length / 2.0, peak, -a, peak / a);
            }
            // The route's open end is closer than the ramp. It leaves at the
            // speed it reaches, or arrives at the speed it can lose.
            (false, true) => self.push(from, 0.0, a, (2.0 * length / a).sqrt()),
            (true, false) => {
                let entry = (2.0 * a * length).sqrt();
                self.push(from, entry, -a, entry / a);
            }
            (true, true) => self.push(from, speed, 0.0, length / speed),
        }
    }

    /// The distance at `seconds` into the cycle.
    fn distance(&self, seconds: f64) -> f64 {
        let index = self.parts.partition_point(|part| part.at <= seconds).saturating_sub(1);
        let part = &self.parts[index];
        let end = self.parts.get(index + 1).map_or(self.seconds, |next| next.at);
        part.after(seconds.clamp(part.at, end) - part.at)
    }

    /// When the mover first reaches `distance`.
    fn second_at(&self, distance: f64) -> f64 {
        let ends = |index: usize| self.parts.get(index + 1).map_or(self.seconds, |next| next.at);
        for (index, part) in self.parts.iter().enumerate() {
            let length = ends(index) - part.at;
            if part.after(length) >= distance {
                let away = distance - part.from;
                if away <= 0.0 {
                    return part.at;
                }
                // The first root of `accel t² / 2 + speed t = away`.
                let root = (part.speed * part.speed + 2.0 * part.accel * away).max(0.0).sqrt();
                return part.at + (2.0 * away / (part.speed + root)).min(length);
            }
        }
        self.seconds
    }
}

impl PacePart {
    fn after(&self, t: f64) -> f64 {
        self.from + (self.speed + 0.5 * self.accel * t) * t
    }
}

impl PathInterval {
    /// The phase this interval ends at on `path`.
    pub fn end(&self, path: &PreparedPath) -> PathPhase {
        self.at(path, 1.0)
    }
    /// The phase after the fraction `t` (`0..=1`) of this interval: a cut keeps
    /// the interval's own mapping, so a prefix is never re-paced.
    pub fn at(&self, path: &PreparedPath, t: f64) -> PathPhase {
        path.reduce(self.from.0 + self.travel * t.clamp(0.0, 1.0))
    }
}

#[cfg(test)]
mod reference_resolution_tests {
    use super::*;

    fn table() -> Vec<(String, KinematicPath)> {
        vec![
            // A room built in Rust rather than LDtk can carry a path whose
            // authored id is blank — LDtk's converter falls back to the entity
            // name and then the iid, and nothing outside it does.
            (
                String::new(),
                KinematicPath::line(Vec2::ZERO, Vec2::ZERO, 1.0),
            ),
            (
                "lab_patrol".to_string(),
                KinematicPath::line(Vec2::new(0.0, 0.0), Vec2::new(64.0, 0.0), 40.0),
            ),
        ]
    }

    /// A padded authored reference names the same path a clean one does, and a
    /// blank one names nothing. The whole point of the rule living in one
    /// place: a leading space in an NPC's `patrol_path_id` used to disable that
    /// patrol silently, because a miss here degrades to "no motion" rather than
    /// to an error anyone sees.
    #[test]
    fn an_authored_reference_is_trimmed_and_a_blank_one_names_nothing() {
        let paths = table();
        let clean = resolve_kinematic_path(&paths, "lab_patrol");
        assert!(clean.is_some(), "precondition: the clean spelling resolves");
        assert_eq!(
            resolve_kinematic_path(&paths, "  lab_patrol "),
            clean,
            "padding around an authored reference must not change what it names"
        );
        assert!(
            resolve_kinematic_path(&paths, "   ").is_none(),
            "a whitespace-only reference names nothing — it must NOT fall through \
             onto a path whose own id happens to be blank"
        );
    }
}

#[cfg(test)]
mod prepared_path_tests {
    use super::*;

    fn path(points: &[(f32, f32)], mode: KinematicPathMode, offset: f32) -> KinematicPath {
        KinematicPath { points: points.iter().map(|&(x, y)| Vec2::new(x, y)).collect(), speed: 10.0, mode,
            start_offset_seconds: offset, stops: Vec::new() }
    }

    /// Two coincident waypoints used to spin a looping cursor forever: a
    /// zero-length leg consumed no distance. Prepared, the repeat is gone and
    /// a step returns.
    #[test]
    fn coincident_waypoints_cannot_stall_a_loop() {
        for mode in [KinematicPathMode::Loop, KinematicPathMode::PingPong] {
            let prepared = PreparedPath::prepare(&path(&[(0.0, 0.0), (0.0, 0.0), (10.0, 0.0)], mode, 0.0)).unwrap();
            assert_eq!(prepared.points().len(), 2, "{mode:?}");
            let step = prepared.propose(prepared.seed(), 0.5).unwrap();
            assert_eq!(prepared.position(step.end(&prepared)), Vec2::new(5.0, 0.0), "{mode:?}");
        }
        assert_eq!(PreparedPath::prepare(&path(&[(3.0, 3.0), (3.0, 3.0)], KinematicPathMode::Loop, 0.0)),
            Err(PathFault::ZeroLength));
        assert_eq!(PreparedPath::prepare(&path(&[(0.0, 0.0)], KinematicPathMode::Once, 0.0)),
            Err(PathFault::TooFewPoints));
        assert_eq!(PreparedPath::prepare(&KinematicPath { speed: 0.0, ..path(&[(0.0, 0.0), (1.0, 0.0)], KinematicPathMode::Once, 0.0) }),
            Err(PathFault::Speed));
        assert_eq!(PreparedPath::prepare(&path(&[(0.0, 0.0), (f32::NAN, 0.0)], KinematicPathMode::Once, 0.0)),
            Err(PathFault::NonFinite));
    }

    /// `Loop` closes its circuit; `PingPong` reverses and reports its way back;
    /// `Once` holds at its end.
    #[test]
    fn each_mode_closes_reverses_or_holds() {
        let square = [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0)];
        let looped = PreparedPath::prepare(&path(&square, KinematicPathMode::Loop, 0.0)).unwrap();
        let total = 20.0 + 200.0_f64.sqrt();
        assert!((looped.length() - total).abs() < 1e-9);
        assert_eq!(looped.position(PathPhase(total - 1e-9)).round(), Vec2::ZERO, "the closing leg returns to the start");
        let pong = PreparedPath::prepare(&path(&square, KinematicPathMode::PingPong, 0.0)).unwrap();
        assert_eq!(pong.position(PathPhase(25.0)), Vec2::new(10.0, 5.0), "15 back from the far end");
        assert_eq!(pong.direction(PathPhase(25.0)), -1);
        assert_eq!(pong.direction(PathPhase(5.0)), 1);
        let once = PreparedPath::prepare(&path(&square, KinematicPathMode::Once, 0.0)).unwrap();
        let far = once.propose(once.seed(), 100.0).unwrap().end(&once);
        assert_eq!(once.position(far), Vec2::new(10.0, 10.0));
    }

    /// A nonzero offset is where a new mover starts, reduced under its mode.
    #[test]
    fn a_start_offset_seeds_the_phase() {
        let line = [(0.0, 0.0), (10.0, 0.0)];
        // 10 u/s for 1.5 s: 15 along a 10-unit ping-pong is 5 on the way back.
        let pong = PreparedPath::prepare(&path(&line, KinematicPathMode::PingPong, 1.5)).unwrap();
        assert_eq!(pong.position(pong.seed()), Vec2::new(5.0, 0.0));
        assert_eq!(pong.direction(pong.seed()), -1);
        let once = PreparedPath::prepare(&path(&line, KinematicPathMode::Once, 7.0)).unwrap();
        assert_eq!(once.position(once.seed()), Vec2::new(10.0, 0.0));
        assert_eq!(PreparedPath::prepare(&path(&line, KinematicPathMode::Once, -1.0)), Err(PathFault::Offset));
    }

    fn with_stops(points: &[(f32, f32)], speed: f32, mode: KinematicPathMode, stops: &[(usize, f32)]) -> PreparedPath {
        PreparedPath::prepare(&KinematicPath {
            speed,
            stops: stops.iter().map(|&(point, seconds)| PathStop { point, seconds }).collect(),
            ..path(points, mode, 0.0)
        })
        .unwrap()
    }

    /// A mover with stops stands at each for its wait, never passes its
    /// authored speed or the braking rate, and comes round to where it began.
    #[test]
    fn a_mover_waits_at_its_stops_and_moves_smoothly_between_them() {
        let route = [(0.0, 0.0), (1000.0, 0.0), (1100.0, 0.0), (3000.0, 0.0)];
        for (mode, stops) in [
            (KinematicPathMode::PingPong, &[(0, 5.0), (1, 3.0), (2, 0.0), (3, 5.0)][..]),
            (KinematicPathMode::PingPong, &[(1, 3.0)][..]),
            (KinematicPathMode::Loop, &[(1, 3.0), (3, 2.0)][..]),
            (KinematicPathMode::Loop, &[(0, 4.0)][..]),
            (KinematicPathMode::Once, &[(1, 3.0), (3, 2.0)][..]),
        ] {
            let prepared = with_stops(&route, 240.0, mode, stops);
            let dt = 1.0 / 60.0;
            let cycle = prepared.cycle() / 240.0;
            let mut phase = prepared.seed();
            let mut at = prepared.position(phase);
            let mut step = None::<f32>;
            let mut stood = vec![0.0; stops.len()];
            for _ in 0..(cycle * 60.0).round() as usize {
                phase = prepared.propose(phase, dt).unwrap().end(&prepared);
                let next = prepared.position(phase);
                let moved = (next - at).length();
                assert!(moved <= 240.0 * dt + 1e-2, "{mode:?} {stops:?}: moved {moved} at {at:?}");
                // The two turns of the braking rate are the most a step changes by.
                let limit = 2.0 * STOP_ACCELERATION as f32 * dt * dt + 1e-2;
                if let Some(before) = step.filter(|_| mode != KinematicPathMode::PingPong || stops.len() > 1) {
                    assert!((moved - before).abs() <= limit, "{mode:?} {stops:?}: a jerk of {} at {at:?}", moved - before);
                }
                for (stood, (point, _)) in stood.iter_mut().zip(stops) {
                    if (next - Vec2::new(route[*point].0, 0.0)).length() < 0.05 {
                        *stood += dt;
                    }
                }
                (at, step) = (next, Some(moved));
            }
            for (stood, (point, wait)) in stood.iter().zip(stops) {
                let inner = *point != 0 && *point != route.len() - 1;
                let visits = if mode == KinematicPathMode::PingPong && inner { 2.0 } else { 1.0 };
                assert!((stood - wait * visits).abs() < 0.2, "{mode:?} {stops:?}: stood {stood} s at {point}");
            }
            if mode != KinematicPathMode::Once {
                assert!((at - prepared.position(prepared.seed())).length() < 4.5, "{mode:?} {stops:?}: ends at {at:?}");
            }
        }
    }

    /// Where a train is after a long time does not depend on how the time
    /// passed: the clock's word and the live steps agree.
    #[test]
    fn a_stopping_train_is_where_the_clock_says() {
        let route = [(0.0, 0.0), (1000.0, 0.0), (3000.0, 0.0)];
        let train = with_stops(&route, 240.0, KinematicPathMode::PingPong, &[(0, 8.0), (1, 6.0), (2, 8.0)]);
        let mut live = train.seed();
        for tick in 1..=60 * 200 {
            live = train.propose(live, 1.0 / 60.0).unwrap().end(&train);
            if tick % 600 == 0 {
                let told = train.position(train.phase_after(f64::from(tick) / 60.0));
                assert!((train.position(live) - told).length() < 0.1, "tick {tick}: {:?} vs {told:?}", train.position(live));
            }
        }
    }

    /// A stop keeps its waypoint when a repeated point before it is dropped,
    /// and a stop that names no waypoint is refused.
    #[test]
    fn a_stop_names_the_authored_waypoint() {
        let train = with_stops(&[(0.0, 0.0), (0.0, 0.0), (500.0, 0.0), (900.0, 0.0)], 100.0, KinematicPathMode::Once, &[(2, 9.0)]);
        // 5 s at speed, and the braking loses half of 100/160 s.
        assert!((train.position(train.phase_after(8.0)) - Vec2::new(500.0, 0.0)).length() < 0.01);
        let bad = KinematicPath {
            stops: vec![PathStop { point: 7, seconds: 1.0 }],
            ..path(&[(0.0, 0.0), (1.0, 0.0)], KinematicPathMode::Loop, 0.0)
        };
        assert_eq!(PreparedPath::prepare(&bad), Err(PathFault::Stop));
    }

    /// A step across many laps costs one reduction and lands where the same
    /// travel in small steps lands; a cut keeps the interval's mapping.
    #[test]
    fn a_step_across_many_laps_lands_where_small_steps_do() {
        let looped = PreparedPath::prepare(&path(&[(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)],
            KinematicPathMode::Loop, 0.0)).unwrap();
        // 4001 steps of 2.5 s at 10 u/s: 100025 units, 2500 laps of 40 and 25 more.
        let big = looped.propose(PathPhase(3.0), 10_002.5).unwrap().end(&looped);
        let mut small = PathPhase(3.0);
        for _ in 0..4001 { small = looped.propose(small, 2.5).unwrap().end(&looped); }
        assert!((big.0 - small.0).abs() < 1e-6, "{big:?} vs {small:?}");
        assert!((looped.position(big) - Vec2::new(2.0, 10.0)).length() < 1e-4, "{:?}", looped.position(big));
        let step = looped.propose(PathPhase(3.0), 1.0).unwrap();
        assert_eq!(step.at(&looped, 0.5), PathPhase(8.0));
        assert!(looped.propose(PathPhase(0.0), 0.0).is_none() && looped.propose(PathPhase(0.0), f32::NAN).is_none());
    }
}
