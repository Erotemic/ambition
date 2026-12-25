use crate::geometry::{Aabb, AabbExt};
use crate::world::{BlinkWallTier, BlockKind, World};
use crate::Vec2;

use super::events::{BlinkEvent, FrameEvents};
use super::ops::MovementOp;
use super::tuning::AxisSweptParams;
use crate::MotionFrame;

/// Complete a blink: teleport to `to`, damp post-blink velocity,
/// clamp downward speed, clear fast-fall / wall-cling / dash maneuver
/// state, arm the post-blink grace timer + cooldown, and push the
/// `Blink` / `PrecisionBlink` op + `BlinkEvent`. Mutates kinematics
/// (pos, vel), the axis maneuver state (fast_falling, wall cling/climb,
/// dash_timer, blink hold/aim/grace), the blink cluster (cooldown), and
/// pushes blink ops + the BlinkEvent.
pub fn complete_blink_clusters(
    kinematics: &mut crate::body_clusters::BodyKinematics,
    blink: &mut crate::body_clusters::BodyBlinkState,
    state: &mut crate::movement::AxisManeuverState,
    from: Vec2,
    to: Vec2,
    precision: bool,
    frame: MotionFrame,
    tuning: AxisSweptParams,
    events: &mut FrameEvents,
) {
    kinematics.pos = to;
    // Post-blink cleanup happens in the body's LOCAL frame: damp the side (run) velocity, clamp
    // runaway FALL velocity, damp a rising one.
    let damping = if precision { 0.35 } else { 0.55 };
    let max_downward = if precision {
        tuning.abilities.precision_blink_max_downward_speed
    } else {
        tuning.abilities.blink_max_downward_speed
    };
    let mut local_vel = frame.to_local(kinematics.vel);
    local_vel.x *= damping;
    if local_vel.y > max_downward {
        local_vel.y = max_downward;
    } else {
        local_vel.y *= damping;
    }
    kinematics.vel = frame.to_world(local_vel);
    state.fast_falling = false;
    state.wall_hold = crate::WallHold::None;
    // The ledge and the rope belong to the place the body left. Kept, a hang
    // put the body back on its lip in the same tick.
    state.ledge_grab = None;
    state.wire = None;
    state.dash_timer = 0.0;
    // The rope hangs in the place that was left.
    state.wire = None;
    // A blink takes ownership of vertical motion: it teleports the body and
    // rewrites its fall/rise speed above. Any phased-gravity arc in flight is
    // over — leaving it armed lets the pre-blink weak-ascent phase resume once
    // the grace window ends, from state the blink already invalidated. Every
    // other maneuver that seizes vertical motion (dash, dodge, fly, rebound,
    // wall jump, ground/ceiling contact) clears it too.
    state.phased_jump.clear();
    state.blink_grace_timer = tuning.abilities.blink_grace_time;

    blink.cooldown = tuning.abilities.blink_cooldown;
    state.blink_hold_active = false;
    state.blink_hold_timer = 0.0;
    state.blink_aiming = false;
    state.blink_release_pending = false;
    state.blink_aim_offset = frame.side() * (tuning.abilities.blink_distance * kinematics.facing);
    let op = if precision {
        MovementOp::PrecisionBlink
    } else {
        MovementOp::Blink
    };
    events.operations.push(op);
    events.blinks.push(BlinkEvent {
        from,
        to,
        precision,
    });
}

/// Resolve the body's blink destination. Normal blink obeys collision policy;
/// the developer override accepts the requested point.
///
/// `aim` must be the already-resolved world-space direction (the caller owns
/// the zero-stick fallback — "forward along facing" is `frame.side * facing`,
/// a frame-dependent vector this function deliberately does not guess at). A
/// zero `aim` blinks nowhere.
pub fn blink_destination_clusters(
    world: &World,
    kinematics: &crate::body_clusters::BodyKinematics,
    abilities: &crate::body_clusters::BodyAbilities,
    aim: Vec2,
    max_distance: f32,
) -> Vec2 {
    blink_destination_internal(
        world,
        kinematics.pos,
        kinematics.size(),
        &abilities.abilities,
        aim,
        max_distance,
    )
}

/// Resolve a specific aim point under the body's active blink policy.
pub fn blink_destination_to_point_clusters(
    world: &World,
    kinematics: &crate::body_clusters::BodyKinematics,
    abilities: &crate::body_clusters::BodyAbilities,
    target: Vec2,
) -> Vec2 {
    blink_destination_to_point_internal(
        world,
        kinematics.pos,
        kinematics.size(),
        &abilities.abilities,
        target,
    )
}

/// The point a native blink is preparing to reach.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlinkIntent {
    pub target: Vec2,
    /// From the body to where its travel begins: zero, but for a hang.
    clear: Vec2,
    pub precision: bool,
}

impl BlinkIntent {
    pub fn preparing(
        kinematics: &crate::BodyKinematics,
        abilities: &crate::BodyAbilities,
        state: &crate::movement::AxisManeuverState,
        distance: f32,
    ) -> Option<Self> {
        if !abilities.abilities.blink || !state.blink_hold_active {
            return None;
        }
        let precision = state.blink_aiming && abilities.abilities.precision_blink;
        let offset = if precision {
            state.blink_aim_offset
        } else {
            let facing = kinematics.material.orthogonal().x_axis * kinematics.facing;
            state.blink_pending_dir.normalize_or(facing) * distance
        };
        // A hang holds the body a little into the wall of its lip, and a sweep
        // that begins in a solid goes nowhere: it begins just clear of it.
        let clear = state.ledge_grab.map_or(Vec2::ZERO, |grab| {
            kinematics.material.orthogonal().x_axis
                * (grab.contact.wall_normal_x.signum() * (crate::ledge_grab::LEDGE_HANG_OVERLAP + HANG_SKIN))
        });
        Some(Self { target: kinematics.pos + clear + offset, clear, precision })
    }

    pub fn arrival(self, world: &World, kinematics: &crate::BodyKinematics, abilities: &crate::BodyAbilities) -> Vec2 {
        let from = crate::BodyKinematics { pos: self.start(kinematics), ..*kinematics };
        blink_destination_to_point_clusters(world, &from, abilities, self.target)
    }

    /// Where the travel begins.
    pub(crate) fn start(self, kinematics: &crate::BodyKinematics) -> Vec2 {
        kinematics.pos + self.clear
    }
}

/// The gap between a wall and the start of a blink from a hang on it.
const HANG_SKIN: f32 = 0.1;

fn blink_destination_internal(
    world: &World,
    pos: Vec2,
    size: Vec2,
    abilities: &crate::abilities::AbilitySet,
    aim: Vec2,
    max_distance: f32,
) -> Vec2 {
    let direction = aim.normalize_or(Vec2::ZERO);
    blink_destination_to_point_internal(world, pos, size, abilities, pos + direction * max_distance)
}

fn blink_destination_to_point_internal(
    world: &World,
    start: Vec2,
    size: Vec2,
    abilities: &crate::abilities::AbilitySet,
    target: Vec2,
) -> Vec2 {
    if abilities.unrestricted_blink {
        return target;
    }
    let half = size * 0.5;
    let mut target = target;
    target.x = target.x.clamp(half.x, world.size.x - half.x);
    target.y = target.y.clamp(half.y, world.size.y - half.y);
    swept_blink_arrival(world, start, half, abilities, target)
}

/// Sweep the body toward the requested point and retain the last free arrival.
/// The caller selects the travel bounds and the blink-wall permissions.
pub fn swept_blink_arrival(
    world: &World, start: Vec2, half: Vec2, abilities: &crate::abilities::AbilitySet, target: Vec2,
) -> Vec2 {
    let delta = target - start;
    let distance = delta.length();
    if distance <= 1.0e-5 {
        return start;
    }

    let start_body = Aabb::new(start, half);
    let max_t = world
        .first_body_sweep(start_body, delta, |block| {
            blink_path_blocker_abilities(abilities, block.kind)
        })
        .map(|hit| hit.time_of_impact)
        .unwrap_or(1.0);
    let sweep_target = start + delta * max_t;
    last_free_blink_position_abilities(world, abilities, start, sweep_target, half)
}

fn blink_path_blocker_abilities(abilities: &crate::abilities::AbilitySet, kind: BlockKind) -> bool {
    match kind {
        BlockKind::Solid | BlockKind::Barrier => true,
        BlockKind::BlinkWall { tier } => !abilities_can_blink_through(abilities, tier),
        // Neither directional kind blocks a blink PATH: a one-way is not a wall
        // and a bonk-only block is not there at all unless a head is coming up
        // into it, which a blink is not.
        BlockKind::OneWay
        | BlockKind::BonkOnly
        | BlockKind::Hazard
        | BlockKind::PogoOrb
        | BlockKind::Rebound { .. } => false,
    }
}

fn last_free_blink_position_abilities(
    world: &World,
    abilities: &crate::abilities::AbilitySet,
    start: Vec2,
    target: Vec2,
    half: Vec2,
) -> Vec2 {
    let delta = target - start;
    let distance = delta.length();
    if distance <= 1.0e-5 {
        return start;
    }

    let steps = ((distance / 14.0).ceil() as usize).clamp(8, 64);
    let mut last_safe = start;
    for step in 1..=steps {
        let t = step as f32 / steps as f32;
        let candidate = start + delta * t;
        let candidate_aabb = Aabb::new(candidate, half);
        match blink_collision_abilities(world, abilities, candidate_aabb) {
            BlinkCollision::Free => last_safe = candidate,
            BlinkCollision::PassThrough => {}
            BlinkCollision::Blocked => break,
        }
    }
    last_safe
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BlinkCollision {
    Free,
    PassThrough,
    Blocked,
}

fn blink_collision_abilities(
    world: &World,
    abilities: &crate::abilities::AbilitySet,
    aabb: Aabb,
) -> BlinkCollision {
    let mut pass_through = false;
    for block in world.blocks.near(aabb) {
        if !aabb.strict_intersects(block.aabb) {
            continue;
        }
        match block.kind {
            BlockKind::Solid | BlockKind::Barrier => {
                return BlinkCollision::Blocked;
            }
            BlockKind::BlinkWall { tier } => {
                if abilities_can_blink_through(abilities, tier) {
                    pass_through = true;
                } else {
                    return BlinkCollision::Blocked;
                }
            }
            BlockKind::OneWay | BlockKind::BonkOnly => pass_through = true,
            BlockKind::Hazard | BlockKind::PogoOrb | BlockKind::Rebound { .. } => {}
        }
    }
    for chain in world.chains.near(aabb) {
        if chain.kind == crate::world::SurfaceKind::Solid && chain.closed
            && crate::solid_lines::push_out(aabb, &chain.points).is_some()
        {
            return BlinkCollision::Blocked;
        }
    }
    if pass_through {
        BlinkCollision::PassThrough
    } else {
        BlinkCollision::Free
    }
}

fn abilities_can_blink_through(
    abilities: &crate::abilities::AbilitySet,
    tier: BlinkWallTier,
) -> bool {
    match tier {
        BlinkWallTier::Soft => abilities.blink_through_soft_walls,
        BlinkWallTier::Hard => abilities.blink_through_hard_walls,
    }
}
