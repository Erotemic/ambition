//! A body keeps the motion of what it leaves.
//!
//! On a moving support a body's velocity is relative to the support, and the
//! support carries it ([`crate::Contact::surface_velocity`]). When the body
//! leaves, the support's sideways speed goes into its velocity, and
//! [`BodyFlightState::frame_run`] says how much of the velocity that is. Each
//! rule that decides a speed along the run axis (the stick, the stop assist, a
//! dash, a launch) then works on the velocity without that part, so a jump on
//! the roof of a train is the jump that it is on still ground.
//!
//! Only sideways: a lift does not change the height of a jump. A game asks for
//! the rule with `keeps_support_motion`.

use crate::body_clusters::{BodyClustersMut, BodyFlightState, BodyKinematics};
use crate::collision_semantics::{Contact, ContactKind};
use crate::frame::thread::{step_window, MotionAdmission};
use crate::geometry::AabbExt as _;
use crate::{MotionFrame, Vec2, World};

/// A body in the air over a moving block takes the block's present speed when
/// the two differ by less than this (px/s), and the block's top is this near
/// under its feet (px). A train that brakes does not leave its rider ahead.
const FOLLOW_SPEED: f32 = 60.0;
const FOLLOW_DROP: f32 = 420.0;
/// A surface is beside a body that has just walked off it: within this distance
/// (px), along the ground and in height.
const STEP_OFF: f32 = 64.0;

fn add_run(kinematics: &mut BodyKinematics, frame: MotionFrame, run: f32) {
    if run != 0.0 {
        kinematics.vel += frame.side() * run;
    }
}

/// The seconds of the whole tick that a step of `dt` seconds belongs to. A
/// crossing cuts the tick, and a surface states its motion for all of it.
pub(super) fn whole_tick(dt: f32, admission: Option<MotionAdmission<'_>>) -> f32 {
    let [start, end] = step_window(admission);
    if end > start { dt / (end - start) as f32 } else { dt }
}

/// The sideways speed (px/s) of the surface of the last contact of `kind`.
/// `tick` is the time of the whole tick.
fn surface_run(contacts: &[Contact], kind: ContactKind, frame: MotionFrame, tick: f32) -> Option<f32> {
    contacts.iter().rev().find(|contact| contact.kind == kind).map(|contact| contact.surface_velocity.dot(frame.side()) / tick)
}

/// The part of the velocity that is the frame's: zero for a body that stands.
pub(super) fn lent(clusters: &BodyClustersMut<'_>) -> f32 {
    if clusters.ground.on_ground { 0.0 } else { clusters.flight.frame_run }
}

/// Take `run` off the velocity, and [`give_back`] it after the rules that work
/// relative to the frame.
pub(super) fn take_off(clusters: &mut BodyClustersMut<'_>, frame: MotionFrame, run: f32) {
    add_run(clusters.kinematics, frame, -run);
}

pub(super) fn give_back(clusters: &mut BodyClustersMut<'_>, frame: MotionFrame, run: f32) {
    add_run(clusters.kinematics, frame, run);
}

/// The body leaves the support that it stood on: a jump, a drop, a walk over
/// the end, a launch.
pub(super) fn leave(kinematics: &mut BodyKinematics, flight: &mut BodyFlightState, frame: MotionFrame) {
    flight.frame_run = std::mem::take(&mut flight.support_run);
    add_run(kinematics, frame, flight.frame_run);
}

/// Bring the two facts in line with a ground flag that a probe or another
/// system set between the steps.
pub(super) fn reconcile(clusters: &mut BodyClustersMut<'_>, frame: MotionFrame) {
    if !clusters.ground.on_ground {
        if clusters.flight.support_run != 0.0 {
            leave(clusters.kinematics, clusters.flight, frame);
        }
    } else if clusters.flight.frame_run != 0.0 {
        let run = std::mem::take(&mut clusters.flight.frame_run);
        add_run(clusters.kinematics, frame, -run);
        clusters.flight.support_run = run;
    }
}

/// Each moving block that a body in the air is a short way over, or beside by
/// less than `beside` (px): how far under (px), and how far the block goes to the
/// side in this tick (px).
fn moving_under<'w>(world: &'w World, clusters: &BodyClustersMut<'_>, frame: MotionFrame, beside: f32) -> impl Iterator<Item = (f32, f32)> + 'w {
    let (down, side) = (frame.down(), frame.side());
    let body = clusters.kinematics.aabb();
    let feet = body.feet_coord(down);
    let across = move |aabb: &crate::Aabb| {
        let (a, b) = (aabb.min.dot(side), aabb.max.dot(side));
        (a.min(b), a.max(b))
    };
    let (left, right) = across(&body);
    world
        .blocks
        .iter()
        .filter(|block| block.velocity != Vec2::ZERO)
        .filter_map(move |block| {
            let (a, b) = across(&block.aabb);
            // The head side of the block is its top.
            let drop = block.aabb.min.dot(down).min(block.aabb.max.dot(down)) - feet;
            (a < right + beside && b > left - beside && (-1.0..FOLLOW_DROP).contains(&drop)).then_some((drop, block.velocity.dot(side)))
        })
}

/// Follow the present speed of the moving block that the body is over.
pub(super) fn follow(world: &World, clusters: &mut BodyClustersMut<'_>, frame: MotionFrame, tick: f32) {
    if clusters.ground.on_ground || clusters.flight.frame_run == 0.0 || tick <= 0.0 {
        return;
    }
    let near = moving_under(world, clusters, frame, 0.0)
        .map(|(drop, step)| (drop, step / tick))
        .filter(|(_, run)| (run - clusters.flight.frame_run).abs() < FOLLOW_SPEED)
        .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    if let Some((_, run)) = near {
        add_run(clusters.kinematics, frame, run - clusters.flight.frame_run);
        clusters.flight.frame_run = run;
    }
}

/// Whether the train that a body left still goes on under it, a gap between two
/// cars included. A body that flies stays with its train while this is so.
pub(super) fn goes_on_under(world: &World, clusters: &BodyClustersMut<'_>, frame: MotionFrame) -> bool {
    let kept = clusters.flight.frame_run;
    moving_under(world, clusters, frame, STEP_OFF).any(|(_, step)| step * kept > 0.0)
}

/// How far the train goes in this tick under a body that a hit holds in the air
/// over it (px, sideways). The hold is the body's own and the train goes on.
pub(super) fn step_under_a_held_body(world: &World, clusters: &BodyClustersMut<'_>, frame: MotionFrame) -> f32 {
    let kept = clusters.flight.frame_run;
    if clusters.ground.on_ground || kept == 0.0 {
        return 0.0;
    }
    moving_under(world, clusters, frame, 0.0)
        .filter(|(_, step)| step * kept > 0.0)
        .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)))
        .map_or(0.0, |(_, step)| step)
}

/// The side sweep changed the body's speed along the run axis: a wall took it.
/// The body now has the wall's motion.
pub(super) fn meet_wall(clusters: &mut BodyClustersMut<'_>, contacts: &[Contact], frame: MotionFrame, before: Vec2, tick: f32) {
    let along = clusters.kinematics.vel.dot(frame.side());
    if clusters.flight.frame_run == 0.0 || clusters.ground.on_ground || along == before.dot(frame.side()) {
        return;
    }
    let wall = surface_run(contacts, ContactKind::Side, frame, tick).unwrap_or(0.0);
    add_run(clusters.kinematics, frame, wall - along);
    clusters.flight.frame_run = wall;
}

/// The surface that carried the body at `kept` px/s still goes on beside it: the
/// body walked off it. When the train itself stops, none goes on, and its rider
/// stops with it.
fn goes_on_beside(world: &World, clusters: &BodyClustersMut<'_>, frame: MotionFrame, kept: f32, tick: f32) -> bool {
    let (down, side) = (frame.down(), frame.side());
    let body = clusters.kinematics.aabb();
    let (feet, at) = (body.feet_coord(down), clusters.kinematics.pos.dot(side));
    world.blocks.iter().any(|block| {
        let (a, b) = (block.aabb.min.dot(side), block.aabb.max.dot(side));
        let top = block.aabb.min.dot(down).min(block.aabb.max.dot(down));
        (block.velocity.dot(side) - kept * tick).abs() < 0.05
            && (top - feet).abs() < STEP_OFF
            && at > a.min(b) - STEP_OFF
            && at < a.max(b) + STEP_OFF
    })
}

/// The end of a step. `stood` says if the body stood when the sweeps began.
pub(super) fn settle(world: &World, clusters: &mut BodyClustersMut<'_>, contacts: &[Contact], frame: MotionFrame, stood: bool, tick: f32) {
    if !clusters.ground.on_ground {
        if stood {
            leave(clusters.kinematics, clusters.flight, frame);
        }
        return;
    }
    let Some(moved) = surface_run(contacts, ContactKind::Support, frame, tick) else { return };
    let belt = contacts.iter().rev().find(|contact| contact.kind == ContactKind::Support)
        .map_or(0.0, |support| world.drag_of(support).dot(frame.side()));
    let run = moved + belt;
    if !stood {
        // The velocity is relative to the new support from here on.
        add_run(clusters.kinematics, frame, -run);
        clusters.flight.frame_run = 0.0;
    } else {
        // A walk from the train to a floor beside it: the body arrives there at
        // the speed that it had, and its own stop brings it to rest.
        let kept = clusters.flight.support_run;
        if kept != 0.0 && run != kept && goes_on_beside(world, clusters, frame, kept, tick) {
            add_run(clusters.kinematics, frame, kept - run);
        }
    }
    clusters.flight.support_run = run;
}
