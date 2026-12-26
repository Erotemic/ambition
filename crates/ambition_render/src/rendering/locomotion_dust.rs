//! THE SKID: dust at the feet when a fighter starts a dash and when it turns
//! around out of a run. Neither is a `MovementOp` (the initial dash and the
//! turnaround are phases of ordinary ground locomotion, not operations), so
//! the simulation emits nothing for them; this reads the published motion
//! facts and draws on their rising edge. Presentation only: it writes a
//! `VfxMessage` and nothing the simulation reads.

use bevy::prelude::*;

use ambition_platformer2d_core::BodyMotionFacts;
use ambition_platformer2d_shared_tangle::lifecycle::LiveRooms;
use ambition_sim_view::BodyPoseView;
use ambition_time::SimTick;
use ambition_vfx::vfx::{VfxMessage, VfxWriter};
use ambition_vfx::{CueAt, ParticleCue};

/// What each body did last tick, so an edge is one puff and not one a frame.
#[derive(Default)]
pub struct LocomotionDustMemory {
    seen: bevy::platform::collections::HashMap<Entity, (bool, bool)>,
    tick: Option<u64>,
}

pub fn emit_locomotion_dust(
    tick: Res<SimTick>,
    mut memory: Local<LocomotionDustMemory>,
    rooms: LiveRooms,
    bodies: Query<(Entity, &BodyPoseView, &BodyMotionFacts)>,
    mut vfx: VfxWriter,
) {
    if memory.tick == Some(tick.0) {
        return;
    }
    memory.tick = Some(tick.0);
    let mut seen_now = bevy::platform::collections::HashMap::with_capacity(memory.seen.len());
    for (entity, pose, facts) in &bodies {
        let now = (facts.initial_dashing, facts.turning_around);
        let was = memory.seen.get(&entity).copied().unwrap_or_default();
        seen_now.insert(entity, now);
        let dash_started = now.0 && !was.0;
        let turn_started = now.1 && !was.1;
        if !(dash_started || turn_started) {
            continue;
        }
        let feet = pose.pos + pose.gravity_dir * (pose.size.y * 0.5);
        // The skid trails the way the body came from: a dash start throws dust
        // behind the new facing, a turnaround behind the old one.
        let side = if turn_started { pose.facing > 0.0 } else { pose.facing < 0.0 };
        let toward = ambition_platformer2d_core::AccelerationFrame::new(pose.gravity_dir).to_world(ambition_platformer2d_core::Vec2::new(if side { 1.0 } else { -1.0 }, 0.0));
        vfx.for_room(rooms.of(entity)).write(VfxMessage::Cue(CueAt::new(ParticleCue::FootSkid, feet).toward(toward).up(-pose.gravity_dir)));
    }
    memory.seen = seen_now;
}
