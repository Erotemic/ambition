//! The per-frame actor tick.
//!
//! Every actor (was-NPC, was-enemy, dynamic encounter mob) is the SAME ECS
//! cluster; there is no actor *type*. Hostility is the runtime
//! [`ActorDisposition`] state — a peaceful actor flips to hostile in place
//! (`provoke_actor_in_place`) without changing its entity or components.

use super::*;

fn shark_charge_crashed(
    em: &ambition_platformer2d_actor_spawn::body_seed::clusters::ActorMut<'_>,
    is_being_ridden: bool,
    charge_vec: ae::Vec2,
    previous_pos: ae::Vec2,
) -> bool {
    shark_charge_crashed_parts(
        em.caps,
        em.health.alive(),
        em.kin.pos,
        em.kin.vel,
        em.policy.0.chase_speed(em.config.tuning.max_run_speed),
        is_being_ridden,
        charge_vec,
        previous_pos,
    )
}

#[allow(clippy::too_many_arguments)]
fn shark_charge_crashed_parts(
    caps: &ambition_combat::CombatCapabilities,
    alive: bool,
    pos: ae::Vec2,
    vel: ae::Vec2,
    chase_speed: f32,
    is_being_ridden: bool,
    charge_vec: ae::Vec2,
    previous_pos: ae::Vec2,
) -> bool {
    !is_being_ridden
        && caps.charge_crash_explodes
        && alive
        && shark_charge_crashed_geometry(charge_vec, pos, previous_pos, vel, chase_speed)
}

/// True when a fast shark charge along EITHER axis was stopped dead by a wall:
/// the charge speed was high on that axis, yet the body neither moved nor kept
/// any velocity on it. Per-axis so a shark that charges UP into a ceiling (or
/// down into a floor) explodes just like one that rams a side wall — the riderless
/// shark flies vertically + horizontally and crashes on any of them (#98).
fn shark_charge_crashed_geometry(
    charge_vec: ae::Vec2,
    pos: ae::Vec2,
    prev_pos: ae::Vec2,
    vel: ae::Vec2,
    chase_speed: f32,
) -> bool {
    let crashed = |cv: f32, p: f32, pp: f32, v: f32| {
        cv.abs() > chase_speed * 1.5 && (p - pp).abs() < 0.01 && v.abs() < 0.01
    };
    crashed(charge_vec.x, pos.x, prev_pos.x, vel.x)
        || crashed(charge_vec.y, pos.y, prev_pos.y, vel.y)
}

mod crowd_observation;
mod limbs;
mod provoke;
mod update;
pub use limbs::*;
pub use provoke::*;
pub use update::*;

#[cfg(test)]
mod tests;

#[cfg(test)]
mod active_crowd_tests;

#[cfg(test)]
mod scored_move_tests;
