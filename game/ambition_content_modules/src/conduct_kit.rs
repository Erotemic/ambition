//! What several boss modules do with a tick: ease a value, glide to a point,
//! play a cue, throw particles, shake the view, carry a volume and keep the live
//! part of a move.

use ambition_combat_port::{
    BodySound, BodySoundPort, Burst, BurstPort, CameraShake, CameraShakePort, Place, RidingHitbox, RidingHitboxPort,
    RidingKnockback,
};
use ambition_extension_sdk::{Fault, Invocation};
use bevy_math::Vec2;

ambition_extension_sdk::record_value! {
    /// The live part of a boss's move, as its conductor keeps it.
    pub struct LivePart;
    /// The move, by the conductor's own number.
    1 mv: u32,
    /// Whether it strikes, or is still telling.
    2 striking: bool,
    /// Seconds into the part, and its full length.
    3 t: f32,
    4 dur: f32,
    /// The time that the last tick said remains: a part that starts again
    /// shows as this going back up (`BossMovePhase::entered_from`).
    5 remaining: f32,
}

/// A part of a move of a conductor whose moves are `M`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Part<M> {
    pub mv: M,
    pub striking: bool,
    pub t: f32,
    pub dur: f32,
}

impl LivePart {
    pub fn keep<M>(part: Part<M>, code: impl Fn(M) -> u32, remaining: f32) -> Self {
        Self { mv: code(part.mv), striking: part.striking, t: part.t, dur: part.dur, remaining }
    }

    pub fn part<M>(&self, of_code: impl Fn(u32) -> Option<M>) -> Option<Part<M>> {
        of_code(self.mv).map(|mv| Part { mv, striking: self.striking, t: self.t, dur: self.dur })
    }
}

/// Smoothstep: `0..=1`, slow at both ends.
pub fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// `0..=1`, slow at the end.
pub fn ease_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t) * (1.0 - t)
}

/// Step from `at` toward `goal` at no more than `speed`.
pub fn glide(at: Vec2, goal: Vec2, speed: f32, dt: f32) -> Vec2 {
    let to = goal - at;
    let step = speed * dt;
    if to.length() <= step { goal } else { at + to.normalize() * step }
}

pub fn play(inv: &mut Invocation<'_>, cue: &str, at: Vec2) -> Result<(), Fault> {
    inv.submit::<BodySoundPort>(BodySound { cue: cue.into(), at: Place::World(at.into()) })
}

pub fn burst(inv: &mut Invocation<'_>, at: Vec2, count: u32, speed: f32, color: [f32; 4], kind: &str) -> Result<(), Fault> {
    inv.submit::<BurstPort>(Burst { at: at.into(), count, speed, color, kind: kind.into() })
}

pub fn shake(inv: &mut Invocation<'_>, amplitude_px: f32) -> Result<(), Fault> {
    inv.submit::<CameraShakePort>(CameraShake { amplitude_px })
}

/// A volume that rides the boss's body, from an unflipped art box turned to
/// `side`.
pub fn riding(
    inv: &mut Invocation<'_>,
    (centre, half): (Vec2, Vec2),
    side: f32,
    damage: i32,
    knockback: f32,
    life: f32,
    name: &str,
) -> Result<(), Fault> {
    inv.submit::<RidingHitboxPort>(RidingHitbox {
        offset: Vec2::new(centre.x * side, centre.y).into(),
        half_extent: half.into(),
        circle_radius: None,
        damage,
        knockback: RidingKnockback::FeelScale(knockback),
        launch_dir: None,
        lifetime_s: life,
        name: name.into(),
        follows_owner: true,
    })
}
