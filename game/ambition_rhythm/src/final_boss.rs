//! The note highway over the final boss's stage
//! (`docs/planning/game/final-boss.md`).
//!
//! The bossofthegame's band plays the chart of *Make No Mistakes* on a track
//! that rises behind Full Stack's head, in front of the LED wall. It follows
//! the fight and never changes it. Each mistake in his show
//! (`rhai/bossofthegame.rhai`) makes him miss notes on the track, and his
//! instruments stop in the music for that time.
//!
//! The track is lit 3D geometry in the scene of the 2.5D view, seen by that
//! view's own camera. The 2D view and an orthographic view have none: there
//! the player hears the mistake.

use ambition_platformer2d::audio::music::{MusicHold, MusicLayerDuck, MusicPlayback, MusicProduct};
use ambition_platformer2d::boss_encounter::BossConfig;
use ambition_platformer2d::engine_core::{config::world_size_to_bevy, BodyKinematics, RoomGeometry};
use ambition_platformer2d::extension::sdk::{Record, SchemaKey, Value};
use ambition_platformer2d::extension::BodyRecords;
use ambition_platformer2d::platformer::camera_layers::CARD_VIEW_LAYER;
use ambition_platformer2d::platformer::lifecycle::{LiveRoomInstance, LiveRooms};
use ambition_platformer2d::platformer::schedule::GameMode;
use ambition_platformer2d::render::rendering::{PropClip, PropVisual};
use ambition_platformer2d::sfx::{SfxEmitter, SfxId, SfxMessage, SfxWriter};
use ambition_platformer2d::sim_view::{ClipRequest, ClipTime};
use ambition_platformer2d::render::rendering::card_view::{CardProjection, CardViewSettings, SceneGuest};
use bevy::camera::visibility::RenderLayers;
use bevy::prelude::*;
use bevy_note_highway::core::{Performer, Run};
use bevy_note_highway::{Highway, HighwayClock, HighwayLook, HighwayPart, HighwayPerformer, HighwaySystems, NoteHighwayPlugin};

use ambition_platformer2d::render::rendering::actors::rigged::TrackScale;
use ambition_platformer2d::sprite_sheet::character::CharacterAnimator;
use bevy_note_highway::core::Chart;

use crate::songs::{Song, Songs};

const BOSS: &str = "bossofthegame";
const CUE: &str = "make_no_mistakes";
const SHOW: SchemaKey = SchemaKey::new("ambition", "bossofthegame.show", 1);
/// The layers that stop when he misses: his keytar, and Full Stack's guitar,
/// which plays the tune with it (the slots of the cue in `music_cues.ron`).
const HIS_LAYERS: [usize; 2] = [3, 4];
/// The rhythm guitar. The missed note is a guitar's too, so this one steps
/// back to [`RHYTHM_UNDER`] while it sounds.
const RHYTHM_LAYER: usize = 2;
const RHYTHM_UNDER: f32 = 0.3;
/// How long the missed note sounds.
const FLUB_SOUNDS_S: f64 = 0.4;

/// World units of one lane.
const LANE: f32 = 84.0;
/// Where the strike line is: above Full Stack's top, behind its head.
const STRIKE_ABOVE_TOP: f32 = 172.0;
const STRIKE_DEPTH: f32 = -70.0;
/// The climb of the track. The camera looks at it level, so this slope gives
/// what a camera above a flat track sees.
const SLOPE_DEGREES: f32 = 11.5;
/// Lanes of length, and lanes a second.
const LENGTH: f32 = 30.0;
const SPEED: f32 = 11.0;
/// Seconds of notes that one mistake spoils.
const MISTAKE_S: f64 = 0.8;
/// The track paints in this band: in front of each backdrop picture, and
/// behind the room's own scenery and bodies.
const PAINT_BACK: f32 = -60.0;
const PAINT_SPAN: f32 = 8.0;
/// Longer than any depth bias of the track's parts and any place on it.
const PAINT_RANGE: f32 = 12_000.0;

/// The parts of his show that the track reads, by their place in the script's
/// record.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct ShowState {
    started: bool,
    mistakes: u32,
    broken: u32,
    flub_s: f32,
    solo: bool,
    /// The song has started: he is awake.
    sings: bool,
}

impl ShowState {
    fn read(record: &Record) -> Option<Self> {
        let values = record.values();
        let (Value::Bool(started), Value::U32(mistakes), Value::U32(broken), Value::F32(flub_s), Value::Bool(solo), Value::Bool(sings)) =
            (values.first()?, values.get(1)?, values.get(2)?, values.get(4)?, values.get(12)?, values.get(20)?)
        else {
            return None;
        };
        Some(Self { started: *started, mistakes: *mistakes, broken: *broken, flub_s: *flub_s, solo: *solo, sings: *sings })
    }
}

/// The track of one fight.
#[derive(Component)]
pub(crate) struct BossHighway {
    boss: Entity,
    seen: ShowState,
    /// Song time that the track goes on by itself, where no music plays.
    own: f64,
    light: Entity,
    /// Where the track is once it is up, and how long it has been here.
    home: Vec3,
    age: f32,
}

/// The track comes up out of the stage on the first chord, in this time and
/// from this far under its place.
const RISE_S: f32 = 1.3;
const RISE_FROM: f32 = 420.0;

/// The place of the track `age` seconds after the first chord: it comes up
/// fast, goes a little over, and settles.
fn risen(home: Vec3, age: f32) -> Vec3 {
    let t = (age / RISE_S).clamp(0.0, 1.0) - 1.0;
    let eased = 1.0 + 2.2 * t * t * t + 1.2 * t * t;
    home - Vec3::Y * RISE_FROM * (1.0 - eased)
}

/// The track over the final boss's stage, for a game that has his rooms.
pub struct FinalBossHighwayPlugin;

impl Plugin for FinalBossHighwayPlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<NoteHighwayPlugin>() {
            app.add_plugins(NoteHighwayPlugin);
        }
        if !app.world().contains_resource::<Songs>() {
            app.insert_resource(Songs::load().expect("the built-in songs are valid"));
        }
        build(app);
    }
}

fn build(app: &mut App) {
    app.add_systems(
        Update,
        (
            follow_the_fight.before(HighwaySystems::Play),
            paint_behind_the_fight.after(HighwaySystems::Draw),
        )
            .run_if(a_final_boss_is_here),
    );
    app.add_systems(Update, (hold_the_record, the_front_rows_take_sides, pulse_speakers));
}

/// A mistake of his, and the hand on the record, over everything else.
/// Two takes of a missed note, in turn.
const MISSED_NOTES: [&str; 2] = ["show.missed_note", "show.missed_note.02"];
const RECORD_STOP: &str = "show.record_stop";
const RECORD_START: &str = "show.record_start";

fn play(sfx: &mut SfxWriter, cue: &str) {
    debug!("the final boss's show plays {cue}");
    sfx.write(SfxMessage::PlayWithGain { id: SfxId::new(cue), emitter: SfxEmitter::Global, gain: 1.0 });
}

/// His notes leave on the beat of the song, so the song stops when the fight
/// does: the pause scratches the record to a stop, and lets it go again.
fn hold_the_record(mode: Option<Res<State<GameMode>>>, bosses: Query<&BossConfig>, hold: Option<ResMut<MusicHold>>, mut sfx: SfxWriter) {
    let fight = bosses.iter().any(|config| config.behavior.id == BOSS);
    let paused = mode.is_some_and(|mode| *mode.get() == GameMode::Paused);
    if let Some(mut hold) = hold {
        let held = fight && paused;
        if hold.0 != held {
            // A fight that is left from the pause ends with no scratch.
            if fight {
                play(&mut sfx, if held { RECORD_STOP } else { RECORD_START });
            }
            hold.0 = held;
        }
    }
}

/// The kind of a strip of the audience (`boss_crowd.py` of the renderer).
const CROWD: &str = "boss_crowd";
/// How long they are quiet when he stops.
const HUSH_S: f32 = 0.8;
/// Broken streaks that turn the audience to you.
const TURNED: u32 = 2;

/// Whose show it is, as the audience sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CrowdMood {
    His,
    HisSolo,
    Hush,
    Yours,
    YoursRoar,
}

impl CrowdMood {
    fn row(self) -> &'static str {
        match self {
            Self::His => "idle",
            Self::HisSolo => "his_solo",
            Self::Hush => "hush",
            Self::Yours => "yours",
            Self::YoursRoar => "yours_roar",
        }
    }

    /// `down_s`: how long he has been down.
    fn of(show: ShowState, down_s: f32) -> Self {
        if show.flub_s > 0.0 {
            if down_s < HUSH_S { Self::Hush } else { Self::YoursRoar }
        } else if show.solo {
            Self::HisSolo
        } else if show.broken >= TURNED {
            Self::Yours
        } else {
            Self::His
        }
    }
}

/// The front rows are for him as the show opens, and each streak you break
/// wins some of them. When he leaves, they are yours.
fn the_front_rows_take_sides(
    mut commands: Commands,
    time: Res<Time>,
    songs: Res<Songs>,
    playback: Option<Res<MusicPlayback>>,
    bosses: Query<(&BossConfig, &BodyRecords)>,
    rows: Query<(Entity, &PropVisual)>,
    mut fought: Local<bool>,
    mut down_s: Local<f32>,
) {
    let strips = || rows.iter().filter(|(_, prop)| prop.kind == CROWD).map(|(strip, _)| strip);
    if strips().next().is_none() {
        *fought = false;
        return;
    }
    let show = bosses
        .iter()
        .filter(|(config, _)| config.behavior.id == BOSS)
        .find_map(|(_, records)| records.get(&SHOW).and_then(ShowState::read).filter(|show| show.started));
    let mood = match show {
        Some(show) => {
            *fought = true;
            *down_s = if show.flub_s > 0.0 { *down_s + time.delta_secs() } else { 0.0 };
            CrowdMood::of(show, *down_s)
        }
        None if *fought => CrowdMood::YoursRoar,
        None => CrowdMood::His,
    };
    // They keep the song's time: a row of theirs is two beats long.
    let song = songs.0.iter().find(|(song, _)| song.cue == CUE);
    let now = song.and_then(|(song, _)| music_time(playback.as_deref(), song)).unwrap_or_else(|| time.elapsed_secs_f64());
    for strip in strips() {
        let clip = ClipRequest::only(mood.row()).timed(ClipTime::Seconds { elapsed: now as f32, looping: true });
        commands.entity(strip).try_insert(PropClip(clip));
    }
}

/// Without the fight none of this runs, but for the frame that clears it.
fn a_final_boss_is_here(bosses: Query<&BossConfig>, tracks: Query<(), With<BossHighway>>) -> bool {
    !tracks.is_empty() || bosses.iter().any(|config| config.behavior.id == BOSS)
}

/// Time from the start of the chart, including all previous sections.
fn music_time(playback: Option<&MusicPlayback>, song: &Song) -> Option<f64> {
    let group = playback?.current()?;
    let MusicProduct::Section { cue, section, .. } = &group.product else { return None };
    if cue != &song.cue {
        return None;
    }
    let from = song.sections.iter().find(|(name, _)| name == section)?.1;
    Some(from + group.position_seconds?)
}

/// The cone moves out on the beat and settles before the next beat.
/// Read the record position each frame so holds and seeks also move the cones.
fn speaker_scale(chart: &Chart, now: f64) -> f32 {
    let Some((beat, phase)) = chart.beat_at(now) else { return 1.0 };
    let decay = (1.0 - phase / 0.75).max(0.0);
    let lift = if beat.bar { 0.10 } else { 0.07 };
    1.0 + lift * decay * decay
}

#[derive(Component)]
struct SpeakerPulse;

fn pulse_speakers(
    mut commands: Commands,
    songs: Res<Songs>,
    playback: Option<Res<MusicPlayback>>,
    mut active: Query<(Entity, Option<&CharacterAnimator>, &mut TrackScale), With<SpeakerPulse>>,
    bodies: Query<(Entity, &CharacterAnimator), Without<TrackScale>>,
) {
    let pulse = songs.0.iter().find_map(|(song, chart)| {
        let pulse = song.pulse.as_ref()?;
        let now = music_time(playback.as_deref(), song)?;
        Some((pulse, speaker_scale(chart, now)))
    });
    for (entity, animator, mut scale) in &mut active {
        if let Some((spec, factor)) = pulse.filter(|(spec, _)|
            animator.is_some_and(|a| a.spec.target() == spec.target))
        {
            if scale.tracks != spec.tracks {
                scale.tracks.clone_from(&spec.tracks);
            }
            scale.factor = factor;
        } else {
            commands.entity(entity).try_remove::<(SpeakerPulse, TrackScale)>();
        }
    }
    let Some((spec, factor)) = pulse else { return };
    for (entity, animator) in &bodies {
        if animator.spec.target() == spec.target {
            commands.entity(entity).try_insert((SpeakerPulse, TrackScale { tracks: spec.tracks.clone(), factor }));
        }
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn follow_the_fight(
    mut commands: Commands,
    time: Res<Time>,
    settings: Option<Res<CardViewSettings>>,
    songs: Res<Songs>,
    playback: Option<Res<MusicPlayback>>,
    mut duck: Option<ResMut<MusicLayerDuck>>,
    rooms: LiveRooms,
    geometry: Query<(&RoomGeometry, &LiveRoomInstance)>,
    bosses: Query<(Entity, &BossConfig, &BodyRecords, &BodyKinematics)>,
    (mut heard_mistakes, mut spoiled_until, mut sfx): (Local<u32>, Local<f64>, SfxWriter),
    mut tracks: Query<(Entity, &mut BossHighway, &mut Highway, &mut HighwayClock, &mut HighwayPerformer, &mut Transform)>,
) {
    let Some((song, chart)) = songs.0.iter().find(|(song, _)| song.cue == CUE) else { return };
    let shown = settings.is_some_and(|settings| settings.projection == CardProjection::Perspective);
    let show_of = |records: &BodyRecords| records.get(&SHOW).and_then(ShowState::read).filter(|show| show.started);
    let fight = bosses
        .iter()
        .filter(|(_, config, ..)| config.behavior.id == BOSS)
        .find_map(|(boss, _, records, kin)| Some((boss, show_of(records)?, *kin)));

    // His part goes out of the music while he misses, in each view.
    let heard = music_time(playback.as_deref(), song);
    let mut out = false;
    for (track, mut state, mut highway, mut clock, mut performer, mut place) in &mut tracks {
        let Some((_, show, _)) = fight.filter(|(boss, ..)| shown && *boss == state.boss) else {
            commands.entity(track).try_despawn();
            commands.entity(state.light).try_despawn();
            continue;
        };
        state.own += time.delta_secs_f64();
        if state.age < RISE_S {
            state.age += time.delta_secs();
            place.translation = risen(state.home, state.age);
        }
        let now = heard.unwrap_or(state.own);
        // A loop of the music, or another part of it: a new run from there.
        if now < clock.0 - 0.5 || now > clock.0 + 1.0 {
            highway.run = Run::starting_at(chart.clone(), now);
            performer.0 = Performer::flawless();
        }
        clock.0 = now;
        state.own = now;
        if state.own >= chart.duration {
            state.own = song.sections.get(1).map_or(0.0, |section| section.1);
        }
        if show.mistakes != state.seen.mistakes {
            performer.0.fumble(now, MISTAKE_S);
        }
        if show.flub_s > 0.0 && !performer.0.misses(now + 0.2) {
            performer.0.fumble(now, f64::from(show.flub_s));
        }
        if show.solo && !state.seen.solo {
            highway.run.add_star(1.0);
            highway.run.start_star();
        }
        out |= performer.0.misses(now);
        state.seen = show;
    }
    // Each mistake is heard, with a track in the view or without one: a missed
    // note, and then a hole where his part was.
    let mistakes = fight.map_or(0, |(_, show, _)| show.mistakes);
    if mistakes > *heard_mistakes {
        play(&mut sfx, MISSED_NOTES[mistakes as usize % MISSED_NOTES.len()]);
        *spoiled_until = time.elapsed_secs_f64() + MISTAKE_S;
    }
    *heard_mistakes = mistakes;
    if let Some((_, show, _)) = fight {
        out |= show.flub_s > 0.0 || time.elapsed_secs_f64() < *spoiled_until;
    }
    if let Some(duck) = duck.as_mut() {
        let mut next = MusicLayerDuck::default();
        for slot in HIS_LAYERS.into_iter().filter(|_| out) {
            next.0[slot] = 0.0;
        }
        if fight.is_some() && time.elapsed_secs_f64() < *spoiled_until - MISTAKE_S + FLUB_SOUNDS_S {
            next.0[RHYTHM_LAYER] = RHYTHM_UNDER;
        }
        duck.set_if_neq(next);
    }

    let Some((boss, show, kin)) = fight.filter(|(boss, show, _)| shown && show.sings && !tracks.iter().any(|(_, state, ..)| state.boss == *boss)) else {
        return;
    };
    let Some(room) = rooms.of(boss) else { return };
    let Some(size) = geometry.iter().find(|(_, live)| **live == room).map(|(geometry, _)| geometry.0.size) else { return };
    // Full Stack stands in the middle of the room, and he stands on its top.
    let top = kin.pos.y + kin.canonical_size.y * 0.5;
    let at = world_size_to_bevy(size, Vec2::new(size.x * 0.5, top - STRIKE_ABOVE_TOP), STRIKE_DEPTH);
    let own = song.sections.get(1).map_or(0.0, |section| section.1);
    let now = heard.unwrap_or(own);
    let layer = RenderLayers::layer(CARD_VIEW_LAYER);
    // The pictures of the scene carry their own light, and do not see this.
    let light = commands
        .spawn((
            Name::new("boss highway light"),
            DirectionalLight { illuminance: 9_000.0, ..default() },
            Transform::from_xyz(-0.4, 1.0, 1.1).looking_at(Vec3::ZERO, Vec3::Y),
            layer.clone(),
            SceneGuest { of: boss, paint: 0.0 },
        ))
        .id();
    commands.spawn((
        Name::new("boss highway"),
        BossHighway { boss, seen: show, own: now, light, home: at, age: 0.0 },
        Highway::starting_at(chart.clone(), now),
        HighwayClock(now),
        HighwayPerformer(Performer::flawless()),
        HighwayLook { length: LENGTH, speed: SPEED, hit_lights: false, blended: true, ..default() },
        Transform::from_translation(risen(at, 0.0)).with_rotation(Quat::from_rotation_x(SLOPE_DEGREES.to_radians())).with_scale(Vec3::splat(LANE)),
        layer,
    ));
}

/// Put the track's parts in one band of the scene's paint order, and keep
/// their own order in it.
fn paint_behind_the_fight(
    mut commands: Commands,
    materials: Res<Assets<StandardMaterial>>,
    tracks: Query<(&BossHighway, &Children)>,
    parts: Query<(&GlobalTransform, &MeshMaterial3d<StandardMaterial>, Option<&SceneGuest>), With<HighwayPart>>,
) {
    for (track, children) in &tracks {
        for part in children.iter() {
            let Ok((place, material, old)) = parts.get(part) else { continue };
            let Some(material) = materials.get(&material.0) else { continue };
            let order = place.translation().z + material.depth_bias;
            // The renderer adds the bias again.
            let next = SceneGuest { of: track.boss, paint: PAINT_BACK + PAINT_SPAN * order / PAINT_RANGE - material.depth_bias };
            if old != Some(&next) {
                commands.entity(part).try_insert(next);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The record's places are the script's: a field added before these in
    /// `bossofthegame.show` must move them here too.
    #[test]
    fn the_show_is_read_by_the_places_the_script_declares() {
        let script = include_str!("../../ambition_content/rhai/bossofthegame.rhai");
        let from = script.find("key: \"bossofthegame.show\"").unwrap();
        let fields: Vec<_> = script[from..].split("name: \"").skip(1).take(21).map(|field| field.split('"').next().unwrap()).collect();
        assert_eq!((fields[0], fields[1], fields[2], fields[4], fields[12], fields[20]), ("started", "mistakes", "streak_broken", "flub_s", "solo", "sings"));
    }

    #[test]
    fn the_track_comes_up_and_stays() {
        let home = Vec3::new(3.0, 900.0, -70.0);
        assert!((risen(home, 0.0).y - (home.y - RISE_FROM)).abs() < 1e-3);
        assert_eq!(risen(home, RISE_S), home);
        assert_eq!(risen(home, 60.0), home);
    }

    #[test]
    fn the_front_rows_go_from_him_to_you() {
        let show = |broken, flub_s, solo| ShowState { started: true, mistakes: 0, broken, flub_s, solo, sings: true };
        assert_eq!(CrowdMood::of(show(0, 0.0, false), 0.0), CrowdMood::His);
        assert_eq!(CrowdMood::of(show(0, 0.0, true), 0.0), CrowdMood::HisSolo);
        assert_eq!(CrowdMood::of(show(1, 3.0, false), 0.1), CrowdMood::Hush);
        assert_eq!(CrowdMood::of(show(1, 1.0, false), 2.0), CrowdMood::YoursRoar);
        assert_eq!(CrowdMood::of(show(2, 0.0, false), 0.0), CrowdMood::Yours);
    }
}
