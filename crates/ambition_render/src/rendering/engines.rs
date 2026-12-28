//! What a train's engine gives off: a puff and a beat for each length of rail,
//! a whistle before it leaves, its brakes before it stops, and the light of its
//! headlight.
//!
//! The rows are the platform's look (`PlatformLook::engine`). Everything is
//! derived from where the platform is; nothing here moves it.

use bevy::platform::collections::HashMap;

use ambition_platformer2d_core as ae;
use ambition_platformer2d_core::config::world_to_bevy;
use ambition_platformer2d_shared_tangle::gameplay_presentation::CastsLight;
use ambition_platformer2d_shared_tangle::lifecycle::{
    ActiveSessionScope, LiveRoomInstance, RoomInstanceRoot, SessionSpawnScope, SpawnSessionScopedExt,
};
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
/// The engine for the way back lights its lamp and smokes this long before the
/// train leaves.
const STEAM_UP_SECONDS: f64 = 4.5;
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

/// Whether `engine` is the one that works: it is at the front of the way that
/// `platform` goes. At the end of the line the other one takes over just before
/// the train leaves.
fn leads(engine: &PlatformEngine, platform: &MovingPlatformState) -> bool {
    platform.working_way(STEAM_UP_SECONDS).is_some_and(|way| way.x != 0.0 && (way.x > 0.0) == faces_right(engine, platform))
}

/// Whether it faces right now: one that has walked to the other end of its train
/// has turned ([`MovingPlatformState::turned_to`]).
fn faces_right(engine: &PlatformEngine, platform: &MovingPlatformState) -> bool {
    engine.faces_right != platform.turned_to().is_some_and(|way| way < 0.0)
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
            let Some(engine) = look.engine.as_ref().filter(|engine| platform.is_footing() && leads(engine, platform)) else { continue };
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

/// The beam of a headlight: round lights in a row, each one farther ahead of
/// the lens, lower, wider and weaker. They stand close together, so they show
/// as one beam and not as a row of lamps. (Ahead, below, radius, intensity.)
const BEAM: [(f32, f32, f32, f32); 8] = [
    (4.0, 0.0, 44.0, 0.9),
    (50.0, 5.0, 72.0, 0.4),
    (105.0, 12.0, 100.0, 0.33),
    (170.0, 21.0, 130.0, 0.28),
    (250.0, 32.0, 160.0, 0.24),
    (345.0, 45.0, 190.0, 0.2),
    (455.0, 58.0, 220.0, 0.16),
    (580.0, 72.0, 250.0, 0.12),
];
const HEADLIGHT: [f32; 3] = [1.0, 0.91, 0.68];

/// One light of the beam of a leading engine: its room, its platform and its
/// place in [`BEAM`].
#[derive(Component, Clone, Debug, PartialEq, Eq, Hash)]
pub struct HeadlightBeam(LiveRoomInstance, String, usize);

/// The headlight of each engine at the front of its train. What draws the
/// night and a dark room reads the lights ([`CastsLight`]); by day they show
/// nothing.
pub fn light_the_line(
    mut commands: Commands,
    session: Option<Res<ActiveSessionScope>>,
    rooms: Query<(&LiveRoomInstance, &ae::RoomGeometry, &MovingPlatformSet), With<RoomInstanceRoot>>,
    looks: Option<Res<PlatformLooks>>,
    mut beams: Query<(Entity, &HeadlightBeam, &mut Transform)>,
) {
    let mut wanted: HashMap<HeadlightBeam, Transform> = HashMap::new();
    for (room, world, set) in &rooms {
        for platform in &set.0 {
            let Some(look) = platform.visual.as_ref().and_then(|kind| looks.as_ref()?.0.get(kind)) else { continue };
            let Some(engine) = look.engine.as_ref().filter(|engine| platform.is_footing() && leads(engine, platform)) else { continue };
            let Some(lens) = engine.headlight_px else { continue };
            let lens = sheet_place(look, platform, platform.pos, lens);
            let way = if faces_right(engine, platform) { 1.0 } else { -1.0 };
            for (n, (ahead, below, ..)) in BEAM.into_iter().enumerate() {
                let at = world_to_bevy(&world.0, lens + ae::Vec2::new(ahead * way, below), 0.0);
                wanted.insert(HeadlightBeam(*room, platform.id.clone(), n), Transform::from_translation(at));
            }
        }
    }
    for (entity, beam, mut transform) in &mut beams {
        match wanted.remove(beam) {
            Some(place) => {
                transform.set_if_neq(place);
            }
            None => commands.entity(entity).despawn(),
        }
    }
    let Some(scope) = SessionSpawnScope::for_optional_active_session(session.as_deref()) else { return };
    for (beam, place) in wanted {
        let (_, _, radius, intensity) = BEAM[beam.2];
        commands.spawn_session_scoped(
            scope.in_room(Some(beam.0)),
            (Name::new("Headlight beam"), beam, place, Visibility::Inherited, CastsLight { radius, intensity, color: HEADLIGHT }),
        );
    }
}

/// Run condition of [`run_the_engines`] and [`light_the_line`]: a game has a look with an engine.
pub fn engines_are_authored(looks: Option<Res<PlatformLooks>>) -> bool {
    looks.is_some_and(|looks| looks.0.values().any(|look| look.engine.is_some()))
}
