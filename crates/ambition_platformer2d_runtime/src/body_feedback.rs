//! Emit movement feedback for every integrated body.

use bevy::prelude::*;
use ambition_platformer2d_actor::body::BodyFrameOutput;
use crate::movement_fx::{
    arm_ground_contact_anim_overlay, arm_movement_anim_overlays, emit_movement_fx, update_air_jump_fall,
};
use ambition_platformer2d_core::BodyKinematics;
use ambition_characters::actor::{BodyAnimFacts, BodyCombat, CharacterForm};
use ambition_characters::prepared::SessionCast;
use ambition_platformer2d_shared_tangle::{
    camera_ease::{CameraShakeRequest, PlayerBlinkCameraState, hard_fall_shake_amplitude},
    frame_env::ResolvedMotionFrame,
    lifecycle::InRoomInstance,
    markers::PlayerEntity,
};
use ambition_sfx::{BodyPresentationSource, SfxWriter};
use ambition_vfx::vfx::VfxWriter;

/// Publish each body's effects once after its movement step.
pub(crate) fn emit_body_movement_feedback(
    mut sfx: SfxWriter,
    mut vfx: VfxWriter,
    // A request, not the live shake: this runs in the simulation, and a landing
    // a correction erases must not have moved the camera.
    mut shake: MessageWriter<CameraShakeRequest>,
    bodies: Query<(Entity, &BodyKinematics, &BodyFrameOutput), Changed<BodyFrameOutput>>,
    mut recipients: Query<(
        Option<&mut BodyAnimFacts>,
        Option<&BodyCombat>,
        Option<&mut PlayerBlinkCameraState>,
        Option<&BodyPresentationSource>,
        Option<&InRoomInstance>,
        // A player's body, whose room a view shows.
        Has<PlayerEntity>,
        Option<&CharacterForm>,
    )>,
    cast: SessionCast,
    playback: Query<&ambition_combat::moveset::MovePlayback>,
    frames: Query<&ResolvedMotionFrame>,
) {
    for (entity, kin, output) in &bodies {
        if output.reset.is_some() { continue; }
        let events = &output.events;
        let transition = events.ground_contact;
        let landing_speed = transition.landing_impact_speed();
        let changed_ground = transition != ambition_platformer2d_core::GroundContactTransition::Unchanged;
        let movement_fx = !events.operations.is_empty() || !events.blinks.is_empty()
            || landing_speed.is_some()
            || events.contacts.iter().any(|contact| contact.kind == ambition_platformer2d_core::collision_semantics::ContactKind::Side);
        let Ok((anim, combat, blink_camera, source, room, followed, worn)) = recipients.get_mut(entity) else {
            continue;
        };
        if movement_fx {
            let down = frames.get(entity).map_or(ambition_platformer2d_core::DEFAULT_GRAVITY_DIR, ResolvedMotionFrame::down);
            let character = worn.and_then(|worn| cast.get()?.get(worn.id()));
            let ring = character.map(|character| character.ground_ring).unwrap_or_default();
            let beats = events.operations.contains(&ambition_platformer2d_core::MovementOp::DoubleJump);
            if let Some((fx, scale)) = character.and_then(|character| character.air_jump_vfx.as_ref()).filter(|_| beats) {
                vfx.for_room(room.map(|room| room.0)).write(ambition_vfx::vfx::VfxMessage::Effect {
                    pos: kin.pos + down * kin.half_extent().dot(down.abs()),
                    fx: ambition_vfx::fx::FxId::new(fx),
                    scale: *scale,
                    pose: ambition_vfx::FxPose { mirror: kin.facing < 0.0, angle: ambition_platformer2d_core::Vec2::Y.angle_to(down) },
                });
            }
            emit_movement_fx(&mut sfx, &mut vfx.for_room(room.map(|room| room.0)),
                events, *kin, down, source.map(BodyPresentationSource::id), ring);
        }
        if let Some(mut anim) = anim {
            if !events.blinks.is_empty() {
                anim.blink_arrival_left = ambition_characters::actor::body::BLINK_ARRIVAL_POSE_SECS;
            }
            if changed_ground {
                arm_ground_contact_anim_overlay(&mut anim, transition);
            }
            if !events.operations.is_empty() {
                arm_movement_anim_overlays(&mut anim, events);
            }
            if anim.air_jump_apex_armed || anim.air_jump_fall_picture_left > 0.0
                || events.operations.contains(&ambition_platformer2d_core::MovementOp::DoubleJump)
            {
                let interrupted = anim.held
                    || combat.is_some_and(BodyCombat::is_knocked)
                    || playback.get(entity).is_ok_and(|playing| !playing.settled());
                update_air_jump_fall(&mut anim, events, interrupted);
            }
        }
        if let Some(mut blink_camera) = blink_camera {
            for blink in &events.blinks {
                blink_camera.start_blink(blink.from);
            }
        }
        if followed && landing_speed.is_some() {
            let amplitude_px = hard_fall_shake_amplitude(landing_speed);
            if amplitude_px > 0.0 { shake.write(CameraShakeRequest { amplitude_px, room: room.map(|room| room.0) }); }
        }
    }
}
