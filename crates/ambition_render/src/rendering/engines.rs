//! What a train's engine gives off: a puff and a beat for each length of rail,
//! a whistle before it leaves, its brakes before it stops, and the light of its
//! headlight.
//!
//! The rows are the platform's look (`PlatformLook::engine`). Everything is
//! derived from where the platform is; nothing here moves it.

use bevy::platform::collections::HashMap;

use ambition_platformer2d_core as ae;
use ambition_platformer2d_core::config::world_to_bevy;
use ambition_platformer2d_shared_tangle::gameplay_presentation::{CastsLight, LightBeam};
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

use super::moving_platforms::{sheet_place, sheet_scale, PlatformLooks};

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
/// How far the rail is under the middle of a cab's roof, which is the platform.
const FEET_DOWN: f32 = 264.0;
/// A train is heard from further off than a footstep.
const HEARD: (f32, f32) = (260.0, 2600.0);

/// The ticks between two grains of the jets, which is half of one: each comes in as the last one goes.
const JET_TICKS: u64 = 24;

/// What an engine did on the last tick, so that each beat is one sound.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EngineBeat {
    beat: i64,
    speed: f32,
    leaves: bool,
    doing: Doing,
}

/// What an engine does with its body.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Doing {
    #[default]
    Rolls,
    Rises,
    Stands,
    Walks,
    Flies,
    Folds,
}

impl Doing {
    /// What `platform` does now. A change of form after it stood is its fold.
    fn of(platform: &MovingPlatformState, flies: bool, before: Option<Doing>) -> Self {
        match platform.form() {
            None => Self::Rolls,
            Some(_) if platform.walks().is_some() => if flies { Self::Flies } else { Self::Walks },
            Some(form) if form.left <= 0.0 => Self::Stands,
            Some(_) if matches!(before, Some(Self::Stands | Self::Walks | Self::Flies | Self::Folds)) => Self::Folds,
            Some(_) => Self::Rises,
        }
    }
}

/// What an engine gives off this tick.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct GivenOff {
    /// How hard it puffs, `0..=1`.
    puff: Option<f32>,
    beat: bool,
    whistle: bool,
    brake: bool,
    stands: bool,
    folds: bool,
    step: bool,
    jets: bool,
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
    if now.doing != Doing::Rolls {
        return GivenOff {
            whistle: now.doing == Doing::Stands && now.leaves && !before.leaves,
            brake: before.doing == Doing::Flies && now.doing != Doing::Flies,
            stands: now.doing == Doing::Rises && before.doing != Doing::Rises,
            folds: now.doing == Doing::Folds && before.doing != Doing::Folds,
            step: (now.doing == Doing::Walks && now.beat != before.beat)
                || (before.doing == Doing::Flies && now.doing != Doing::Flies),
            jets: now.doing == Doing::Flies && (before.doing != Doing::Flies || tick % JET_TICKS == 0),
            ..GivenOff::default()
        };
    }
    let beat = now.speed > 1.0 && now.beat != before.beat;
    GivenOff {
        puff: beat
            .then(|| 0.4 + 0.6 * (now.speed / FULL_SPEED).min(1.0))
            .or((now.speed <= 1.0 && tick % IDLE_PUFF_TICKS == 0).then_some(0.0)),
        // It coasts with its brakes on.
        beat: beat && !(now.speed < before.speed - 0.5),
        whistle: now.leaves && !before.leaves,
        brake: now.speed < BRAKE_SPEED && before.speed >= BRAKE_SPEED && now.speed > 1.0,
        ..GivenOff::default()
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
            // An engine on its feet has no steam up, but it is heard.
            let Some(engine) = look.engine.as_ref().filter(|engine| !platform.is_footing() || leads(engine, platform)) else { continue };
            let key = (*room, platform.id.clone());
            let before = last.1.get(&key).copied();
            let doing = Doing::of(platform, look.flies.is_some(), before.map(|before| before.doing));
            let beat_px = match doing {
                // Two steps in each round of its walk.
                Doing::Walks => look.walks_px.map_or(engine.beat_px, |round| round * 0.5 * sheet_scale(look, platform)),
                _ => engine.beat_px,
            };
            let state = EngineBeat {
                beat: (platform.pos.x / beat_px).floor() as i64,
                speed: platform.last_delta().x.abs() * TICKS_PER_SECOND,
                // One that has just folded must whistle before it goes, so it is not said to leave while it stands.
                leaves: match doing {
                    Doing::Rolls => platform.leaves_in(WHISTLE_SECONDS),
                    Doing::Stands if look.flies.is_some() => platform.leaves_in(0.5),
                    _ => false,
                },
                doing,
            };
            let given = give_off(before, state, tick.0);
            now.insert(key, state);
            let chimney = sheet_place(look, platform, platform.pos, engine.chimney_px);
            // Between its soles, for one on its feet.
            let feet = platform.pos + ae::Vec2::new(0.0, FEET_DOWN - look.flies.as_ref().zip(platform.walked(platform.pos.x))
                .map_or(0.0, |(flies, gone)| flies.lift(gone, sheet_scale(look, platform)) + flies.hover_px * sheet_scale(look, platform)));
            if given.whistle && doing == Doing::Stands && (tick.0 / 60) % 3 == 0 {
                if let Some(shoes) = look.flies.as_ref().and_then(|flight| flight.shoes.as_ref()) {
                    vfx.for_room(Some(*room)).write(VfxMessage::SpeechBubble {
                        speaker: None, mood: None, text: shoes.warning.clone(),
                        pos: sheet_place(look, platform, platform.pos, [look.frame_px[0] * 0.5, 0.]),
                    });
                }
            }
            if let Some((shoes, gone)) = look.flies.as_ref().and_then(|flight| flight.shoes.as_ref())
                .zip(platform.walked(platform.pos.x))
            {
                let power = (gone.min(1. - gone) * 20.).clamp(0., 1.);
                for outlet in shoes.outlets(gone) {
                    let pos = sheet_place(look, platform, platform.pos, outlet);
                    vfx.for_room(Some(*room)).write(VfxMessage::Jet {
                        pos, toward: ae::Vec2::Y, spread: 0.12, count: 3,
                        speed: 240. * power, color: [1., 0.65, 0.16, 1.],
                        kind: ambition_vfx::vfx::ParticleKind::Streak,
                    });
                }
            }
            if before.is_some_and(|b| b.doing == Doing::Flies) && doing != Doing::Flies {
                vfx.for_room(Some(*room)).write(VfxMessage::Cue(CueAt::new(ParticleCue::FootLand, feet)));
            }
            if let Some(strength) = given.puff {
                vfx.for_room(Some(*room)).write(VfxMessage::Cue(CueAt::new(ParticleCue::ChimneyPuff, chimney).strength(strength)));
            }
            let Some(sfx) = sfx.as_mut() else { continue };
            for (heard, id, at) in [
                (given.beat, &engine.beat, chimney), (given.whistle, &engine.whistle, chimney), (given.brake, &engine.brake, chimney),
                (given.stands, &engine.stands, chimney), (given.folds, &engine.folds, chimney),
                (given.step, &engine.step, feet), (given.jets, &engine.jets, feet),
            ] {
                if heard && !id.is_empty() {
                    sfx.write(SfxMessage::Play { id: SfxId::new(id), emitter: emitter(at, *room) });
                }
            }
        }
    }
    last.1 = now;
}

fn emitter(at: ae::Vec2, room: LiveRoomInstance) -> SfxEmitter {
    SfxEmitter::Spatial { shape: SfxShape::Point(at), falloff: SfxFalloff::new(HEARD.0, HEARD.1), space: sfx_space(Some(room)) }
}

/// The beam of a headlight: how far it goes, how much lower it is for each
/// unit of way, and its shape.
const BEAM_REACH: f32 = 860.0;
const BEAM_DROP: f32 = 0.1;
const BEAM: LightBeam = LightBeam { lens: 16.0, spread: 0.3 };
const HEADLIGHT: [f32; 3] = [1.0, 0.91, 0.68];

/// The beam of a leading engine: its room and its platform.
#[derive(Component, Clone, Debug, PartialEq, Eq, Hash)]
pub struct HeadlightBeam(LiveRoomInstance, String);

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
            let at = world_to_bevy(&world.0, lens, 0.0);
            let turn = Quat::from_rotation_z((-BEAM_DROP).atan2(way));
            wanted.insert(HeadlightBeam(*room, platform.id.clone()), Transform::from_translation(at).with_rotation(turn));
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
        commands.spawn_session_scoped(
            scope.in_room(Some(beam.0)),
            (Name::new("Headlight beam"), beam, place, Visibility::Inherited, BEAM,
                CastsLight { radius: BEAM_REACH, intensity: 0.95, color: HEADLIGHT }),
        );
    }
}

/// Run condition of [`run_the_engines`] and [`light_the_line`]: a game has a look with an engine.
pub fn engines_are_authored(looks: Option<Res<PlatformLooks>>) -> bool {
    looks.is_some_and(|looks| looks.0.values().any(|look| look.engine.is_some()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(doing: Doing, beat: i64, leaves: bool) -> EngineBeat {
        EngineBeat { beat, speed: 0.0, leaves, doing }
    }

    #[test]
    fn a_change_of_form_is_one_sound_and_a_fold_is_followed_by_a_whistle() {
        let line = [
            (Doing::Rolls, 0, false), (Doing::Rises, 0, false), (Doing::Rises, 0, false), (Doing::Stands, 0, false),
            (Doing::Walks, 0, false), (Doing::Walks, 1, false), (Doing::Walks, 1, false), (Doing::Stands, 1, false),
            (Doing::Folds, 1, false), (Doing::Folds, 1, false), (Doing::Rolls, 1, true), (Doing::Rolls, 1, true),
        ];
        let (mut before, mut heard) = (None, Vec::new());
        for (doing, beat, leaves) in line {
            let now = at(doing, beat, leaves);
            let given = give_off(before, now, 1);
            for (yes, name) in [(given.stands, "stands"), (given.step, "step"), (given.folds, "folds"), (given.whistle, "whistle")] {
                if yes { heard.push(name); }
            }
            before = Some(now);
        }
        assert_eq!(heard, ["stands", "step", "folds", "whistle"]);
    }
}
