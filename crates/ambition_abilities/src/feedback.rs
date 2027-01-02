//! What an extension module shows and plays: the same requests in each body
//! phase, so an author learns them one time.
//!
//! Each request is drawn, heard or felt in the live room of its scope
//! ([`LiveRooms::of`]). A room script's scope is the room itself: it has no
//! body, so a place at the body is refused there.

use ambition_combat_port::{
    AttackMarkPort, BodySoundPort, BurstPort, CameraShakePort, CaptionPort, CuePort, EffectPort, LightningAuraPort,
    LightningPort, SpeechBubblePort, Where,
};
use ambition_extension_host::{ExtensionAppExt, ExtensionOutbox, LowersIn};
use ambition_platformer2d_core as ae;
use ambition_platformer2d_shared_tangle::camera_ease::CameraShakeRequest;
use ambition_platformer2d_shared_tangle::lifecycle::LiveRooms;
use ambition_time::WorldTime;
use ambition_vfx::vfx::{AttackMarks, ParticleKind, VfxMessage, VfxWriter};
use bevy::prelude::*;


const OWNER: &str = "ambition_abilities";

/// Install the feedback requests in each body phase. Call it after the other
/// request ports: requests lower in install order, so a place at the body is
/// where a transit of the same call put it.
pub fn install(app: &mut App) {
    use ambition_extension_host::install_submitted_request_in_body_phases as in_body_phases;
    // A composition with these ports has their messages, whether or not
    // anything else in it draws or shakes.
    app.add_message::<ambition_vfx::vfx::VfxInRoom>()
        .add_message::<CameraShakeRequest>()
        .init_resource::<AttackMarks>();
    in_body_phases!(app, EffectPort, OWNER, lower_effects);
    in_body_phases!(app, BurstPort, OWNER, lower_bursts);
    in_body_phases!(app, CuePort, OWNER, lower_cues);
    in_body_phases!(app, BodySoundPort, OWNER, lower_body_sounds);
    in_body_phases!(app, CameraShakePort, OWNER, lower_camera_shakes);
    in_body_phases!(app, SpeechBubblePort, OWNER, lower_speech_bubbles);
    in_body_phases!(app, CaptionPort, OWNER, lower_captions);
    in_body_phases!(app, LightningPort, OWNER, lower_lightning);
    in_body_phases!(app, LightningAuraPort, OWNER, lower_lightning_auras);
    in_body_phases!(app, AttackMarkPort, OWNER, lower_attack_marks);
    expire_attack_marks_in::<ambition_extension_host::InActorThink>(app);
    expire_attack_marks_in::<ambition_extension_host::InTechniqueExecution>(app);
    expire_attack_marks_in::<ambition_extension_host::InWieldedUse>(app);
    expire_attack_marks_in::<ambition_extension_host::InBossConduct>(app);
    expire_attack_marks_in::<ambition_extension_host::InModuleEntityTick>(app);
    expire_attack_marks_in::<ambition_extension_host::InBodyContact>(app);
    expire_attack_marks_in::<ambition_extension_host::InHitReaction>(app);
}

fn expire_attack_marks_in<L: LowersIn>(app: &mut App) {
    app.install_extension_lowering_maintenance(
        L::PHASE,
        expire_attack_marks::<L>.run_if(|marks: Res<AttackMarks>| !marks.0.is_empty()),
    );
}

/// Lower `ambition.feedback.effect` into `VfxMessage::Effect`.
fn lower_effects<L: LowersIn>(
    mut outbox: ResMut<ExtensionOutbox>,
    mut vfx: VfxWriter,
    rooms: LiveRooms,
    places: ambition_combat::place::WhereReads,
) {
    for submitted in outbox.drain::<EffectPort>(&L::PHASE) {
        let effect = submitted.value;
        let Ok(pos) = places.point(submitted.scope, &effect.at, None) else {
            warn!("extension entry {} asked for an effect at a body with no position; refused", submitted.entry);
            continue;
        };
        vfx.for_room(rooms.of(submitted.scope)).write(VfxMessage::Effect {
            pos,
            fx: ambition_vfx::fx::FxId::new(&effect.fx),
            scale: effect.scale,
            // The port turns clockwise in the world (+Y down); a pose turns
            // counter-clockwise on screen (+Y up).
            pose: ambition_vfx::FxPose { mirror: false, angle: -effect.angle },
        });
    }
}

/// Lower `ambition.feedback.burst` into `VfxMessage::Burst`.
fn lower_bursts<L: LowersIn>(
    mut outbox: ResMut<ExtensionOutbox>,
    mut vfx: VfxWriter,
    rooms: LiveRooms,
) {
    for submitted in outbox.drain::<BurstPort>(&L::PHASE) {
        let burst = submitted.value;
        let Some(kind) = ParticleKind::named(&burst.kind) else {
            warn!("extension entry {} asked for a burst of {:?}; refused", submitted.entry, burst.kind);
            continue;
        };
        vfx.for_room(rooms.of(submitted.scope)).write(
            VfxMessage::Burst {
                pos: Vec2::from(burst.at),
                count: burst.count,
                speed: burst.speed,
                color: burst.color,
                kind,
            },
        );
    }
}

/// Lower `ambition.feedback.cue` into `VfxMessage::Cue`.
fn lower_cues<L: LowersIn>(
    mut outbox: ResMut<ExtensionOutbox>,
    mut vfx: VfxWriter,
    rooms: LiveRooms,
) {
    use ambition_vfx::cue::{CueAt, ParticleCue};
    for submitted in outbox.drain::<CuePort>(&L::PHASE) {
        let asked = submitted.value;
        let Some(cue) = ParticleCue::named(&asked.cue) else {
            warn!("extension entry {} asked for the particle cue {:?}; refused", submitted.entry, asked.cue);
            continue;
        };
        let at = CueAt { size: asked.size, ..CueAt::new(cue, Vec2::from(asked.at)) }
            .toward(Vec2::from(asked.toward))
            .strength(asked.strength);
        vfx.for_room(rooms.of(submitted.scope)).write(VfxMessage::Cue(at));
    }
}

/// Lower `ambition.feedback.body_sound`: the body, or the room, is heard as
/// itself.
fn lower_body_sounds<L: LowersIn>(
    mut outbox: ResMut<ExtensionOutbox>,
    mut sfx: ambition_sfx::BodySfxWriter,
    places: ambition_combat::place::WhereReads,
    rooms: LiveRooms,
) {
    for submitted in outbox.drain::<BodySoundPort>(&L::PHASE) {
        let sound = submitted.value;
        let Ok(pos) = places.point(submitted.scope, &sound.at, None) else {
            warn!("extension entry {} asked for a sound at a body with no position; refused", submitted.entry);
            continue;
        };
        sfx.in_space(ambition_vfx::sfx_space(rooms.of(submitted.scope))).write_for(
            submitted.scope,
            ambition_sfx::SfxMessage::Play {
                id: ambition_sfx::SfxId::new(&sound.cue),
                emitter: (pos).into(),
            },
        );
    }
}

/// Lower `ambition.feedback.camera_shake`: an intent that the presentation
/// applies on the confirmed frame.
fn lower_camera_shakes<L: LowersIn>(
    mut outbox: ResMut<ExtensionOutbox>,
    mut shake: MessageWriter<CameraShakeRequest>,
    rooms: LiveRooms,
) {
    for submitted in outbox.drain::<CameraShakePort>(&L::PHASE) {
        shake.write(CameraShakeRequest {
            amplitude_px: submitted.value.amplitude_px,
            room: rooms.of(submitted.scope),
        });
    }
}

/// Lower `ambition.feedback.speech_bubble` into `VfxMessage::SpeechBubble`,
/// in the live room of the body the entry ran for.
fn lower_speech_bubbles<L: LowersIn>(
    mut outbox: ResMut<ExtensionOutbox>,
    mut vfx: VfxWriter,
    rooms: LiveRooms,
    bodies: Query<&ae::BodyKinematics>,
) {
    // How far over the top of a body its own line can start.
    const OVER_HEAD: f32 = 160.0;
    for submitted in outbox.drain::<SpeechBubblePort>(&L::PHASE) {
        let bubble = submitted.value;
        let pos = ae::Vec2::from(bubble.at);
        // A line over the head of the body the entry ran for is that body's: it
        // goes with the body, and takes the place of the last thing it said. A
        // line at another point (a mount's growl, a word on the floor) is not.
        let speaker = bodies.get(submitted.scope).is_ok_and(|body| {
            let over = body.pos.y - body.size().y * 0.5 - pos.y;
            (pos.x - body.pos.x).abs() <= body.size().x * 0.5 && (0.0..OVER_HEAD).contains(&over)
        });
        vfx.for_room(rooms.of(submitted.scope)).write(VfxMessage::SpeechBubble {
            mood: None,
            speaker: speaker.then_some(submitted.scope), pos, text: bubble.text,
        });
    }
}

/// Lower `ambition.feedback.caption` into `VfxMessage::Caption`, in the live
/// room of the body the entry ran for.
fn lower_captions<L: LowersIn>(
    mut outbox: ResMut<ExtensionOutbox>,
    mut vfx: VfxWriter,
    rooms: LiveRooms,
) {
    for submitted in outbox.drain::<CaptionPort>(&L::PHASE) {
        let caption = submitted.value;
        vfx.for_room(rooms.of(submitted.scope)).write(VfxMessage::Caption {
            text: caption.text,
            seconds: caption.duration_s.max(0.0),
        });
    }
}

/// Lower `ambition.feedback.lightning` (a bolt that shows, not one that
/// hurts: that is a ray) into `VfxMessage::Lightning`: a body end follows the
/// asking body, and the lease key is scoped to it. A room script has no body:
/// its bolts have world ends, and the key is scoped to the room.
fn lower_lightning<L: LowersIn>(
    places: ambition_combat::place::WhereReads,
    mut outbox: ResMut<ExtensionOutbox>,
    mut vfx: VfxWriter,
    rooms: LiveRooms,
) {
    use ambition_vfx::{LightningEnd, LightningKey, LightningLook};
    for submitted in outbox.drain::<LightningPort>(&L::PHASE) {
        let bolt = submitted.value;
        let Some(mut look) = LightningLook::named(&bolt.look) else {
            warn!("extension entry {} asked for lightning that looks {:?}; refused", submitted.entry, bolt.look);
            continue;
        };
        if let Some(glow) = bolt.glow {
            look = look.tinted(glow);
        }
        let owner = submitted.scope;
        let end = |end: Where| match end {
            Where::World(at) => Some(LightningEnd::World(ae::Vec2::from(at))),
            Where::Offset(offset) => Some(LightningEnd::Body { owner, offset: ae::Vec2::from(offset) }),
            Where::Body => Some(LightningEnd::Body { owner, offset: ae::Vec2::ZERO }),
            at => places.point(owner, &at, None).ok().map(LightningEnd::World),
        };
        let (Some(from), Some(to)) = (end(bolt.from), end(bolt.to)) else {
            warn!("extension lightning needs world or body endpoints");
            continue;
        };
        vfx.for_room(rooms.of(owner)).write(VfxMessage::Lightning {
            key: LightningKey::scoped(Some(owner), &bolt.key),
            from,
            to,
            look,
            hold: bolt.hold_s,
        });
    }
}

/// Lower `ambition.feedback.lightning_aura` into `VfxMessage::LightningAura`
/// on the asking body.
fn lower_lightning_auras<L: LowersIn>(
    mut outbox: ResMut<ExtensionOutbox>,
    mut vfx: VfxWriter,
    rooms: LiveRooms,
) {
    use ambition_vfx::{LightningKey, LightningLook};
    for submitted in outbox.drain::<LightningAuraPort>(&L::PHASE) {
        let aura = submitted.value;
        let Some(mut look) = LightningLook::named(&aura.look) else {
            warn!("extension entry {} asked for an aura that looks {:?}; refused", submitted.entry, aura.look);
            continue;
        };
        if let Some(glow) = aura.glow {
            look = look.tinted(glow);
        }
        let owner = submitted.scope;
        vfx.for_room(rooms.of(owner)).write(VfxMessage::LightningAura {
            key: LightningKey::scoped(Some(owner), &aura.key),
            owner,
            center: ae::Vec2::from(aura.center),
            half: ae::Vec2::from(aura.half),
            look,
            hold: aura.hold_s,
        });
    }
}

/// Lower `ambition.combat.attack_mark`. A phase replaces its own marks only.
/// [`expire_attack_marks`] takes away what is not asked for again.
fn lower_attack_marks<L: LowersIn>(
    mut outbox: ResMut<ExtensionOutbox>,
    mut marks: ResMut<AttackMarks>,
    time: Res<WorldTime>,
    rooms: LiveRooms,
    mut attacks: Query<&mut ambition_characters::brain::BossAttackState>,
) {
    use ambition_vfx::vfx::{AttackMark, AttackMarkKey, MarkShape};

    let requests = outbox.drain::<AttackMarkPort>(&L::PHASE);
    let dt = time.sim_dt();
    if dt <= 0.0 || requests.is_empty() {
        return;
    }
    marks.0.retain(|mark| {
        mark.phase != L::PHASE.0
            || !requests.iter().any(|next| next.scope == mark.key.owner && next.entry == mark.key.entry && next.value.slot == mark.key.slot)
    });
    for submitted in requests {
        let mark = submitted.value;
        let center = ae::Vec2::from(mark.center);
        let half = ae::Vec2::from(mark.half_extent);
        let Some(room) = rooms.of(submitted.scope) else {
            continue;
        };
        if !center.is_finite() || !half.is_finite() || half.min_element() <= 0.0
            || !mark.progress.is_finite() || !mark.angle.is_finite()
        {
            continue;
        }
        let Some(shape) = MarkShape::named(&mark.shape) else {
            bevy::log::warn_once!("an attack mark has no shape `{}`", mark.shape);
            continue;
        };
        if !mark.active && matches!(shape, MarkShape::Ground) && mark.angle == 0.0 {
            if let Ok(mut attack) = attacks.get_mut(submitted.scope) {
                if attack.telegraph_profile.is_some() {
                    attack.warnings.push((center, half));
                }
            }
        }
        marks.0.push(AttackMark {
            key: AttackMarkKey { owner: submitted.scope, entry: submitted.entry, slot: mark.slot },
            room,
            center,
            half,
            progress: mark.progress.clamp(0.0, 1.0),
            active: mark.active,
            shape,
            angle: mark.angle,
            color: mark.color,
            // This tick's `expire_attack_marks` takes its step back off.
            hold_s: mark.hold_s.max(0.0) + dt,
            phase: L::PHASE.0,
        });
    }
}

/// Take away each mark of the phase `L` that was not asked for again and has no
/// time left to stay. It runs on every tick: the lowering of a request is
/// skipped on a tick with no request, and a move that ends asks for nothing.
fn expire_attack_marks<L: LowersIn>(
    mut marks: ResMut<AttackMarks>,
    time: Res<WorldTime>,
    rooms: LiveRooms,
) {
    let dt = time.sim_dt();
    if dt <= 0.0 {
        return;
    }
    marks.0.retain_mut(|mark| {
        if mark.phase != L::PHASE.0 {
            return true;
        }
        mark.hold_s -= dt;
        mark.hold_s >= 0.0 && rooms.of(mark.key.owner) == Some(mark.room)
    });
}

#[cfg(test)]
mod tests;
