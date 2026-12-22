//! The song's position, as a record under a hand.
//!
//! [`Platter::stop`] and [`Platter::start`] move the position through a
//! scratch. An audio thread that reads the song at each position plays the
//! scratch, and a track that shows each position moves with it. The start
//! turns the record back, so that the player sees the next notes come again.

/// A point of a scratch: seconds into it, the song's offset, and its speed.
type Key = (f64, f64, f64);

/// The hand stops the record.
const STOP: [Key; 5] = [(0.0, 0.0, 1.0), (0.09, 0.05, 0.0), (0.21, -0.17, 0.0), (0.32, 0.03, 0.0), (0.52, -0.06, 0.0)];
/// The hand turns the record back and lets it go.
const START: [Key; 5] = [(0.0, 0.0, 0.0), (0.12, -0.15, 0.0), (0.24, 0.06, 0.0), (0.58, -0.95, 0.0), (0.86, -0.82, 1.0)];

#[derive(Clone, Copy, Debug, PartialEq)]
enum Motion {
    Playing,
    Stopped,
    /// In a scratch from `from`, which began `elapsed` seconds ago.
    Scratch { starts: bool, from: f64, elapsed: f64 },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Platter {
    position: f64,
    motion: Motion,
}

impl Platter {
    pub fn playing_from(position: f64) -> Self {
        Self { position, motion: Motion::Playing }
    }

    pub fn position(&self) -> f64 {
        self.position
    }

    /// The song plays, or a scratch is about to let it play.
    pub fn is_going(&self) -> bool {
        matches!(self.motion, Motion::Playing | Motion::Scratch { starts: true, .. })
    }

    /// The song is not in a scratch and does not stand still.
    pub fn is_playing(&self) -> bool {
        self.motion == Motion::Playing
    }

    pub fn stop(&mut self) {
        if self.is_going() {
            self.motion = Motion::Scratch { starts: false, from: self.position, elapsed: 0.0 };
        }
    }

    pub fn start(&mut self) {
        if !self.is_going() {
            self.motion = Motion::Scratch { starts: true, from: self.position, elapsed: 0.0 };
        }
    }

    /// Let `seconds` pass, and give the new position. It can be before the
    /// start of the song.
    pub fn advance(&mut self, seconds: f64) -> f64 {
        match self.motion {
            Motion::Playing => self.position += seconds,
            Motion::Stopped => {}
            Motion::Scratch { starts, from, elapsed } => {
                let elapsed = elapsed + seconds;
                let keys = if starts { &START } else { &STOP };
                let (length, rest, _) = keys[keys.len() - 1];
                if elapsed < length {
                    self.position = from + offset(keys, elapsed);
                    self.motion = Motion::Scratch { starts, from, elapsed };
                } else if starts {
                    self.position = from + rest + (elapsed - length);
                    self.motion = Motion::Playing;
                } else {
                    self.position = from + rest;
                    self.motion = Motion::Stopped;
                }
            }
        }
        self.position
    }
}

/// The offset at `at` seconds: a cubic from each key to the next.
fn offset(keys: &[Key], at: f64) -> f64 {
    let next = keys.partition_point(|key| key.0 <= at).clamp(1, keys.len() - 1);
    let ((t0, y0, v0), (t1, y1, v1)) = (keys[next - 1], keys[next]);
    let span = t1 - t0;
    let t = (at - t0) / span;
    let (t2, t3) = (t * t, t * t * t);
    (2.0 * t3 - 3.0 * t2 + 1.0) * y0
        + (t3 - 2.0 * t2 + t) * span * v0
        + (3.0 * t2 - 2.0 * t3) * y1
        + (t3 - t2) * span * v1
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The same scratch at any step size, and no jump in it: a jump is a
    /// click in the sound.
    #[test]
    fn a_scratch_is_smooth_and_does_not_depend_on_the_step() {
        let run = |step: f64| {
            let mut platter = Platter::playing_from(10.0);
            let mut fastest: f64 = 0.0;
            let mut go = |platter: &mut Platter, seconds: f64| {
                for _ in 0..(seconds / step).round() as usize {
                    let before = platter.position();
                    fastest = fastest.max((platter.advance(step) - before).abs() / step);
                }
            };
            go(&mut platter, 1.0);
            platter.stop();
            go(&mut platter, 1.0);
            let stopped = platter.position();
            platter.start();
            go(&mut platter, 2.0);
            (stopped, platter.position(), fastest)
        };
        let (stopped, end, fastest) = run(1.0 / 48_000.0);
        assert!((stopped - 10.94).abs() < 1e-6, "{stopped}");
        assert!((end - (stopped - 0.82 + 1.14)).abs() < 1e-6, "{end}");
        assert!(fastest < 6.0, "{fastest}");
        let coarse = run(1.0 / 60.0);
        assert!((coarse.1 - end).abs() < 0.02, "{} {end}", coarse.1);
    }

    #[test]
    fn a_stop_during_a_start_stops() {
        let mut platter = Platter::playing_from(5.0);
        platter.stop();
        platter.advance(0.1);
        platter.start();
        assert!(platter.is_going());
        platter.advance(0.1);
        platter.stop();
        platter.advance(1.0);
        let rest = platter.position();
        assert_eq!(platter.advance(1.0), rest);
    }
}
