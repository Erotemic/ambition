//! What a train's engine gives off: a puff and a beat for each length of rail,
//! a whistle before it leaves, and its brakes before it stops.
//!
//! The rows are the platform's look (`PlatformLook::engine`). Everything is
//! derived from where the platform is; nothing here moves it.

use std::collections::HashMap;

use ambition_platformer2d_core as ae;
use ambition_platformer2d_shared_tangle::lifecycle::{LiveRoomInstance, RoomInstanceRoot};
use ambition_platformer2d_world::{collision::MovingPlatformSet, platforms::MovingPlatformState};
use ambition_sfx::{SfxEmitter, SfxFalloff, SfxId, SfxMessage, SfxShape, SfxWriter};
use ambition_sprite_sheet::prop_sheets::PlatformEngine;
use ambition_time::SimTick;
use ambition_vfx::vfx::{VfxMessage, VfxWriter};
use ambition_vfx::{sfx_space, CueAt, ParticleCue};
use bevy::prelude::*;

use super::moving_platforms::{sheet_place, PlatformLooks};

/// The ticks between two puffs of an engine that waits with its steam up.
const IDLE_PUFF_TICKS: u64 = 36;
/// The whistle comes this long before the engine leaves.
const WHISTLE_SECONDS: f64 = 2.4;
/// The brakes are heard from this speed (world px/s) to the stop.
const BRAKE_SPEED: f32 = 250.0;
/// The speed at which the chimney throws its puffs highest.
const FULL_SPEED: f32 = 420.0;
const TICKS_PER_SECOND: f32 = 60.0;
/// A train is heard from further off than a footstep.
const HEARD: (f32, f32) = (260.0, 2600.0);

/// What an engine did on the last tick, so that each beat is one sound.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EngineBeat {
    beat: i64,
    speed: f32,
    leaves: bool,
}

/// What an engine gives off this tick.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct GivenOff {
    /// How hard it puffs, `0..=1`.
    puff: Option<f32>,
    beat: bool,
    whistle: bool,
    brake: bool,
}

/// Whether `engine` is at the front of the way that `platform` goes.
fn leads(engine: &PlatformEngine, platform: &MovingPlatformState) -> bool {
    platform.path_heading().is_some_and(|way| way.x != 0.0 && (way.x > 0.0) == engine.faces_right)
}

fn give_off(before: Option<EngineBeat>, now: EngineBeat, tick: u64) -> GivenOff {
    let Some(before) = before else { return GivenOff::default() };
    let beat = now.speed > 1.0 && now.beat != before.beat;
    GivenOff {
        puff: beat
            .then(|| 0.4 + 0.6 * (now.speed / FULL_SPEED).min(1.0))
            .or((now.speed <= 1.0 && tick % IDLE_PUFF_TICKS == 0).then_some(0.0)),
        // It coasts with its brakes on.
        beat: beat && !(now.speed < before.speed - 0.5),
        whistle: now.leaves && !before.leaves,
        brake: now.speed < BRAKE_SPEED && before.speed >= BRAKE_SPEED && now.speed > 1.0,
    }
}

/// Smoke and sound of each engine at the front of its train.
pub fn run_the_engines(
    tick: Res<SimTick>,
    rooms: Query<(&LiveRoomInstance, &MovingPlatformSet), With<RoomInstanceRoot>>,
    looks: Option<Res<PlatformLooks>>,
    mut last: Local<(u64, HashMap<(LiveRoomInstance, String), EngineBeat>)>,
    mut vfx: VfxWriter,
    mut sfx: Option<SfxWriter>,
) {
    // A tick that a rewind plays again is not heard again.
    if tick.0 <= last.0 && last.0 - tick.0 < 600 {
        return;
    }
    last.0 = tick.0;
    let Some(looks) = looks else { return };
    let mut now = HashMap::with_capacity(last.1.len());
    for (room, set) in &rooms {
        for platform in &set.0 {
            let Some(look) = platform.visual.as_ref().and_then(|kind| looks.0.get(kind)) else { continue };
            let Some(engine) = look.engine.as_ref().filter(|engine| leads(engine, platform)) else { continue };
            let state = EngineBeat {
                beat: (platform.pos.x / engine.beat_px).floor() as i64,
                speed: platform.last_delta().x.abs() * TICKS_PER_SECOND,
                leaves: platform.leaves_in(WHISTLE_SECONDS),
            };
            let key = (*room, platform.id.clone());
            let given = give_off(last.1.get(&key).copied(), state, tick.0);
            now.insert(key, state);
            let chimney = sheet_place(look, platform, platform.pos, engine.chimney_px);
            if let Some(strength) = given.puff {
                vfx.for_room(Some(*room)).write(VfxMessage::Cue(CueAt::new(ParticleCue::ChimneyPuff, chimney).strength(strength)));
            }
            let Some(sfx) = sfx.as_mut() else { continue };
            for (heard, id) in [(given.beat, &engine.beat), (given.whistle, &engine.whistle), (given.brake, &engine.brake)] {
                if heard && !id.is_empty() {
                    sfx.write(SfxMessage::Play { id: SfxId::new(id), emitter: emitter(chimney, *room) });
                }
            }
        }
    }
    last.1 = now;
}

fn emitter(at: ae::Vec2, room: LiveRoomInstance) -> SfxEmitter {
    SfxEmitter::Spatial { shape: SfxShape::Point(at), falloff: SfxFalloff::new(HEARD.0, HEARD.1), space: sfx_space(Some(room)) }
}

/// Run condition of [`run_the_engines`]: a game has a look with an engine.
pub fn engines_are_authored(looks: Option<Res<PlatformLooks>>) -> bool {
    looks.is_some_and(|looks| looks.0.values().any(|look| look.engine.is_some()))
}
