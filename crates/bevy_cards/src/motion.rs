//! Motion: an entity travels from one pose to another along an eased arc.
//!
//! Presentation moves every card and chip with a [`Motion`]. Its clock is the
//! table's presentation clock ([`PresentationClock`]), which runs at the
//! chosen speed and can be told to finish everything at once. Nothing in the
//! game waits on a motion; a motion only shows what already happened.

use bevy::prelude::*;

/// The presentation's clock: real time times the speed. A skip finishes every
/// motion in flight on the next update.
#[derive(Resource, Clone, Copy, Debug)]
pub struct PresentationClock {
    pub speed: f32,
    /// Seconds of presentation time this frame.
    pub delta: f32,
    pub elapsed: f32,
    /// Finish every motion now.
    pub finish_all: bool,
    /// Seconds each frame stands for, instead of the frame's real time: for
    /// recordings, where a frame takes as long as its readback.
    pub fixed_step: Option<f32>,
}

impl Default for PresentationClock {
    fn default() -> Self {
        Self { speed: 1.0, delta: 0.0, elapsed: 0.0, finish_all: false, fixed_step: None }
    }
}

/// An easing curve.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Ease {
    Linear,
    /// Fast out, slow in: things that land.
    #[default]
    OutCubic,
    InOutCubic,
    /// Overshoots a little and settles: things placed with a flourish.
    OutBack,
    /// A quick settle with one small bounce: chips dropping on a stack.
    OutBounce,
}

impl Ease {
    pub fn apply(self, t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        match self {
            Ease::Linear => EaseFunction::Linear.sample_clamped(t),
            Ease::OutCubic => EaseFunction::CubicOut.sample_clamped(t),
            Ease::InOutCubic => EaseFunction::CubicInOut.sample_clamped(t),
            // The table's own two: Bevy's `BackOut` overshoots by 10% and
            // its `BounceOut` bounces higher; a card placed or a chip
            // dropped wants less.
            Ease::OutBack => {
                let c1 = 1.4;
                let c3 = c1 + 1.0;
                1.0 + c3 * (t - 1.0).powi(3) + c1 * (t - 1.0).powi(2)
            }
            Ease::OutBounce => {
                let n1 = 7.5625;
                let d1 = 2.75;
                if t < 1.0 / d1 {
                    n1 * t * t
                } else if t < 2.0 / d1 {
                    let t = t - 1.5 / d1;
                    n1 * t * t + 0.75
                } else if t < 2.5 / d1 {
                    let t = t - 2.25 / d1;
                    n1 * t * t + 0.9375
                } else {
                    let t = t - 2.625 / d1;
                    n1 * t * t + 0.984375
                }
            }
        }
    }
}

/// What happens when a motion ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum OnArrive {
    #[default]
    Stay,
    Despawn,
}

/// A travel from `from` to `to`, starting `delay` presentation seconds from
/// when it was added. `arc` lifts the path's middle by that many units (a
/// card tossed rather than slid). `spin` adds turns about Z on the way.
#[derive(Component, Clone, Debug)]
pub struct Motion {
    pub from: Transform,
    pub to: Transform,
    pub delay: f32,
    pub duration: f32,
    pub ease: Ease,
    pub arc: f32,
    pub spin: f32,
    pub elapsed: f32,
    pub on_arrive: OnArrive,
}

impl Motion {
    pub fn new(from: Transform, to: Transform, duration: f32) -> Self {
        Self { from, to, delay: 0.0, duration, ease: Ease::OutCubic, arc: 0.0, spin: 0.0, elapsed: 0.0, on_arrive: OnArrive::Stay }
    }

    pub fn delay(mut self, delay: f32) -> Self {
        self.delay = delay;
        self
    }

    pub fn ease(mut self, ease: Ease) -> Self {
        self.ease = ease;
        self
    }

    pub fn arc(mut self, arc: f32) -> Self {
        self.arc = arc;
        self
    }

    pub fn spin(mut self, turns: f32) -> Self {
        self.spin = turns;
        self
    }

    pub fn then_despawn(mut self) -> Self {
        self.on_arrive = OnArrive::Despawn;
        self
    }

    /// Progress 0..1 after the delay.
    pub fn progress(&self) -> f32 {
        if self.duration <= 0.0 {
            return if self.elapsed >= self.delay { 1.0 } else { 0.0 };
        }
        ((self.elapsed - self.delay) / self.duration).clamp(0.0, 1.0)
    }

    pub fn done(&self) -> bool {
        self.elapsed >= self.delay + self.duration
    }

    pub fn sample(&self) -> Transform {
        let t = self.progress();
        let e = self.ease.apply(t);
        let mut out = Transform {
            translation: self.from.translation.lerp(self.to.translation, e),
            rotation: self.from.rotation.slerp(self.to.rotation, e),
            scale: self.from.scale.lerp(self.to.scale, e),
        };
        // A parabola peaking mid-flight, on the linear clock so it is symmetric.
        out.translation.y += self.arc * 4.0 * t * (1.0 - t);
        if self.spin != 0.0 {
            out.rotate_z(self.spin * std::f32::consts::TAU * e);
        }
        // Rise toward the viewer while in the air, so a moving card passes over
        // the cards it crosses; land at the destination's own depth.
        if self.arc != 0.0 || self.from.translation.z != self.to.translation.z {
            out.translation.z = self.to.translation.z.max(self.from.translation.z) + 50.0 * (t * (1.0 - t)).sqrt();
            if t >= 1.0 {
                out.translation.z = self.to.translation.z;
            }
        }
        out
    }
}

/// A flip about the vertical axis: the width closes to nothing, the face
/// changes, and the width opens again.
#[derive(Component, Clone, Copy, Debug)]
pub struct Flip {
    pub delay: f32,
    pub duration: f32,
    pub elapsed: f32,
    /// The face shows after the flip.
    pub to_face_up: bool,
    /// The face has been swapped (the midpoint passed).
    pub swapped: bool,
    /// The width the card had at rest when the flip began.
    pub base_x: Option<f32>,
}

impl Flip {
    pub fn new(to_face_up: bool, delay: f32, duration: f32) -> Self {
        Self { delay, duration, elapsed: 0.0, to_face_up, swapped: false, base_x: None }
    }

    /// The width factor now: 1 → 0 → 1.
    pub fn width(&self) -> f32 {
        if self.duration <= 0.0 {
            return 1.0;
        }
        let t = ((self.elapsed - self.delay) / self.duration).clamp(0.0, 1.0);
        (2.0 * t - 1.0).abs().powf(0.8)
    }

    pub fn past_midpoint(&self) -> bool {
        self.elapsed - self.delay >= self.duration * 0.5
    }

    pub fn done(&self) -> bool {
        self.elapsed >= self.delay + self.duration
    }
}

/// A pulse of scale and lift, for emphasis (a winning card, a chip landing).
#[derive(Component, Clone, Copy, Debug)]
pub struct Pulse {
    pub delay: f32,
    pub duration: f32,
    pub elapsed: f32,
    pub amount: f32,
}

/// The base scale a pulse returns to.
#[derive(Component, Clone, Copy, Debug)]
pub struct RestScale(pub Vec3);

pub(crate) fn tick_clock(time: Res<Time<Real>>, mut clock: ResMut<PresentationClock>) {
    clock.delta = clock.fixed_step.unwrap_or_else(|| time.delta_secs()) * clock.speed;
    clock.elapsed += clock.delta;
}

pub(crate) fn run_motions(
    mut commands: Commands,
    mut clock: ResMut<PresentationClock>,
    mut moving: Query<(Entity, &mut Motion, &mut Transform), Without<Flip>>,
    mut flipping: Query<(Entity, &mut Motion, &mut Transform, &mut Flip)>,
) {
    let delta = if clock.finish_all { f32::INFINITY } else { clock.delta };
    let mut step = |entity: Entity, motion: &mut Motion, transform: &mut Transform, flip: Option<&mut Flip>| {
        motion.elapsed = (motion.elapsed + delta).min(motion.delay + motion.duration + 1.0);
        if motion.elapsed < motion.delay {
            return;
        }
        let mut pose = motion.sample();
        if let Some(flip) = flip {
            // A flip may outlast the travel: it goes on from the full width,
            // not from the narrowed one drawn on arrival.
            if motion.done() {
                flip.base_x = Some(pose.scale.x);
            }
            pose.scale.x *= flip.width();
        }
        *transform = pose;
        if motion.done() {
            match motion.on_arrive {
                OnArrive::Despawn => commands.entity(entity).despawn(),
                OnArrive::Stay => {
                    commands.entity(entity).remove::<Motion>();
                }
            }
        }
    };
    for (entity, mut motion, mut transform) in &mut moving {
        step(entity, &mut motion, &mut transform, None);
    }
    for (entity, mut motion, mut transform, flip) in &mut flipping {
        step(entity, &mut motion, &mut transform, Some(flip.into_inner()));
    }
    clock.finish_all = false;
}

pub(crate) fn run_pulses(
    mut commands: Commands,
    clock: Res<PresentationClock>,
    mut pulses: Query<(Entity, &mut Pulse, &mut Transform, &RestScale), Without<Motion>>,
) {
    for (entity, mut pulse, mut transform, rest) in &mut pulses {
        pulse.elapsed += clock.delta;
        let t = ((pulse.elapsed - pulse.delay) / pulse.duration).clamp(0.0, 1.0);
        let bump = (t * std::f32::consts::PI).sin() * pulse.amount;
        transform.scale = rest.0 * (1.0 + bump);
        if t >= 1.0 {
            transform.scale = rest.0;
            commands.entity(entity).remove::<Pulse>();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eases_start_at_zero_and_end_at_one() {
        for ease in [Ease::Linear, Ease::OutCubic, Ease::InOutCubic, Ease::OutBack, Ease::OutBounce] {
            assert!(ease.apply(0.0).abs() < 1e-4, "{ease:?}");
            assert!((ease.apply(1.0) - 1.0).abs() < 1e-4, "{ease:?}");
        }
    }

    #[test]
    fn a_motion_ends_exactly_at_its_destination() {
        let from = Transform::from_xyz(0.0, 0.0, 1.0);
        let to = Transform::from_xyz(100.0, 50.0, 3.0);
        let mut motion = Motion::new(from, to, 0.5).arc(40.0).spin(1.0);
        motion.elapsed = 10.0;
        let end = motion.sample();
        assert!((end.translation - to.translation).length() < 1e-3);
    }
}
