//! What several boss modules do with a tick: ease a value, glide to a point,
//! play a cue, throw particles, shake the view and carry a volume.

use ambition_combat_port::{
    BodySound, BodySoundPort, Burst, BurstPort, CameraShake, CameraShakePort, Place, RidingHitbox, RidingHitboxPort,
    RidingKnockback,
};
use ambition_extension_sdk::{Fault, Invocation};
use bevy_math::Vec2;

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
