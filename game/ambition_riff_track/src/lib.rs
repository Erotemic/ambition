//! A riff in a fight: the note track of a move that a player can play along
//! with (`MoveSpec::beats`), in front of the fighter.
//!
//! The track goes away from the players into the screen. The notes come out of
//! the background and run over whoever stands on its near end, where the
//! fight is. That end is as wide as the ground that the move hits.
//!
//! The fighter's move owns the riff: its clock, its notes and what a press
//! did. This module only shows it, with the rhythm game's track and none of its
//! rules ([`HighwayTrack`] without a `Highway`). A camera films the 3D track into
//! a picture, and the picture is a sprite of the world, behind the fighters,
//! in each view of it.

use std::sync::Arc;

use ambition_platformer2d::combat::moveset::MovePlayback;
use ambition_platformer2d::engine_core::{config::world_size_to_bevy, BodyKinematics, RoomGeometry};
use ambition_platformer2d::entity_catalog::{MoveBeats, VolumeShape};
use ambition_platformer2d::platformer::camera_layers::{RIFF_RENDER_LAYER, RIFF_VIEWS};
use ambition_platformer2d::platformer::lifecycle::{InRoomInstance, LiveRoomInstance, LiveRooms, LiveSessionScope, SpawnSessionScopedExt as _};
use ambition_platformer2d::render::rendering::{AnimatedWorldSpriteTint, PreparedSpriteFrame, WorldSpriteRaster};
use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::RenderLayers;
use bevy::camera::{ClearColorConfig, ImageRenderTarget, RenderTarget};
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat, TextureUsages};
use bevy_note_highway::core::{Chart, Note, NoteKind, NoteState, RunEvent};
use bevy_note_highway::{HighwayClock, HighwayEvent, HighwayLook, HighwaySystems, HighwayTrack, NoteHighwayPlugin};

const LANES: usize = 5;
/// The part of the track that is seen, in lanes, and its speed in lanes a
/// second. The notes are fast: they are a train.
const LENGTH: f32 = 34.0;
const SPEED: f32 = 27.0;
/// The picture's size in pixels.
const PICTURE: UVec2 = UVec2::new(896, 768);
const FIELD_OF_VIEW: f32 = 46.0;
/// Where the camera is over the track's near end, and what it looks at.
const EYE: Vec3 = Vec3::new(0.0, 4.4, 6.0);
const LOOKS_AT: Vec3 = Vec3::new(0.0, 0.9, -6.0);
/// The ground of a riff whose move states no strike, from the middle of the
/// fighter, in world units.
const GROUND: (f32, f32) = (112.0, 92.0);
/// Seconds that the track takes to open, and to go.
const OPEN_S: f32 = 0.12;
const CLOSE_S: f32 = 0.22;
/// In front of the floor, behind the fighters.
const DEPTH: f32 = 9.0;

/// The track of one fighter's riff.
#[derive(Component)]
struct RiffTrack {
    fighter: Entity,
    instance: u32,
    slot: usize,
    played: u16,
    age: f32,
    /// Seconds since the riff ended.
    gone: Option<f32>,
    picture: Entity,
    parts: [Entity; 2],
}

pub struct RiffPlugin;

impl Plugin for RiffPlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<NoteHighwayPlugin>() {
            app.add_plugins(NoteHighwayPlugin);
        }
        app.add_systems(Update, show_the_riffs.before(HighwaySystems::Draw));
    }
}

/// The notes of a move, as a chart on the move's own clock.
fn chart_of(name: &str, beats: &MoveBeats, duration_s: f32) -> Chart {
    Chart {
        title: name.to_string(),
        lanes: LANES,
        duration: f64::from(duration_s),
        notes: beats
            .beats
            .iter()
            .map(|beat| Note {
                time: f64::from(beat.at_s),
                lanes: 1 << (usize::from(beat.lane) % LANES),
                sustain: 0.0,
                kind: NoteKind::Strum,
                star: false,
            })
            .collect(),
        beats: Vec::new(),
        sections: Vec::new(),
    }
}

/// Write what the move says of its notes to the track. A button is down for a
/// moment after its note is played.
fn follow_the_move(track: &mut HighwayTrack, play: &MovePlayback, beats: &MoveBeats) {
    const DOWN_S: f32 = 0.09;
    track.down = default();
    for (index, (beat, state)) in beats.beats.iter().zip(&mut track.notes).enumerate() {
        let over = play.beats_judged & (1 << index) != 0 || play.t > beat.at_s + beats.window_s;
        *state = if play.beats_played & (1 << index) != 0 {
            track.down[usize::from(beat.lane) % LANES] |= (play.t - beat.at_s).abs() < DOWN_S;
            NoteState::Hit
        } else if over {
            NoteState::Missed
        } else {
            NoteState::Ahead
        };
    }
}

/// The transparent picture that a track's camera draws.
fn picture() -> Image {
    let mut image = Image::new_fill(
        Extent3d { width: PICTURE.x, height: PICTURE.y, depth_or_array_layers: 1 },
        TextureDimension::D2,
        &[0; 4],
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.texture_descriptor.usage = TextureUsages::TEXTURE_BINDING | TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_DST;
    image.sampler = bevy::image::ImageSampler::linear();
    image
}

fn camera_place() -> Transform {
    Transform::from_translation(EYE).looking_at(LOOKS_AT, Vec3::Y)
}

/// Where a place on the track is in the picture, from its middle, in shares of
/// the picture's height (+y up).
fn in_the_picture(place: Vec3) -> Vec2 {
    let seen = camera_place().to_matrix().inverse().transform_point3(place);
    seen.truncate() / (-seen.z * 2.0 * (FIELD_OF_VIEW.to_radians() * 0.5).tan())
}

/// The height of the picture in the world, and its middle from the middle of
/// the strike line (+y up), when the lanes there are `width` wide together.
fn size_and_place(width: f32) -> (f32, f32) {
    let strike = in_the_picture(Vec3::ZERO);
    let edge = in_the_picture(Vec3::new(LANES as f32 * 0.5, 0.0, 0.0));
    let height = width / (2.0 * (edge.x - strike.x));
    (height, -strike.y * height)
}

/// The picture as a sprite that each world renderer draws, not yet shown.
/// The 2.5D view draws only a `WorldSprite` (the tint marker requires it), and
/// reads its color from the prepared frame: change that color with
/// [`WorldSpriteRaster`], and not on the `Sprite`.
fn picture_in_the_world(image: Handle<Image>, width: f32) -> impl Bundle {
    let sprite = Sprite {
        image,
        color: Color::NONE,
        custom_size: Some(Vec2::new(PICTURE.x as f32 / PICTURE.y as f32, 1.0) * size_and_place(width).0),
        ..default()
    };
    (AnimatedWorldSpriteTint, PreparedSpriteFrame::centered(sprite).with_plane())
}

/// The ground that the riff's strikes hit, from the middle of the fighter:
/// how far ahead its middle is, and its half width.
fn ground(play: &MovePlayback) -> (f32, f32) {
    play.spec
        .windows
        .iter()
        .flat_map(|window| &window.volumes)
        .find_map(|volume| match volume.shape {
            VolumeShape::Rect { offset, half_extents } => Some((offset.0, half_extents.0)),
            _ => None,
        })
        .unwrap_or(GROUND)
}

/// The last note of the move is behind it.
fn is_over(play: &MovePlayback) -> bool {
    play.spec.beats.as_ref().and_then(|beats| beats.beats.last()).is_some_and(|last| play.t > last.at_s + 0.16)
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn show_the_riffs(
    mut commands: Commands,
    time: Res<Time>,
    mut images: ResMut<Assets<Image>>,
    scope: LiveSessionScope,
    rooms: LiveRooms,
    geometry: Query<(&RoomGeometry, &LiveRoomInstance)>,
    fighters: Query<(Entity, &MovePlayback, &BodyKinematics)>,
    mut tracks: Query<(Entity, &mut RiffTrack, &mut HighwayTrack, &mut HighwayClock)>,
    mut pictures: Query<(WorldSpriteRaster, &mut Transform), With<AnimatedWorldSpriteTint>>,
    mut events: MessageWriter<HighwayEvent>,
) {
    // Where the picture is: its strike line is on the ground at the feet.
    let placed = |fighter: Entity, kin: &BodyKinematics, play: &MovePlayback| {
        let room = rooms.of(fighter)?;
        let size = geometry.iter().find(|(_, live)| **live == room)?.0 .0.size;
        let feet = kin.pos.y + kin.canonical_size.y * 0.5;
        let (ahead, half) = ground(play);
        let (_, up) = size_and_place(2.0 * half);
        Some(world_size_to_bevy(size, Vec2::new(kin.pos.x + play.facing * ahead, feet), DEPTH) + Vec3::Y * up)
    };
    for (entity, mut track, mut drawn, mut clock) in &mut tracks {
        let dt = time.delta_secs();
        track.age += dt;
        let playing = fighters.get(track.fighter).ok().filter(|(_, play, _)| play.instance == track.instance && play.spec.beats.is_some());
        if let Some((_, play, kin)) = playing {
            clock.0 = f64::from(play.t);
            if let Some(beats) = &play.spec.beats {
                follow_the_move(&mut drawn, play, beats);
            }
            for note in (0..drawn.notes.len()).filter(|note| (play.beats_played & !track.played) & (1 << note) != 0) {
                events.write(HighwayEvent { highway: entity, event: RunEvent::Hit { note } });
            }
            track.played = play.beats_played;
            if is_over(play) && track.gone.is_none() {
                track.gone = Some(0.0);
            }
            if let (Ok((_, mut place)), Some(at)) = (pictures.get_mut(track.picture), placed(track.fighter, kin, play)) {
                place.translation = at;
            }
        } else if track.gone.is_none() {
            track.gone = Some(0.0);
        }
        let mut shown = (track.age / OPEN_S).min(1.0);
        if let Some(gone) = track.gone.as_mut() {
            *gone += dt;
            shown *= 1.0 - (*gone / CLOSE_S).min(1.0);
            if *gone >= CLOSE_S {
                for part in track.parts.into_iter().chain([track.picture, entity]) {
                    commands.entity(part).try_despawn();
                }
                continue;
            }
        }
        if let Ok((mut raster, _)) = pictures.get_mut(track.picture) {
            raster.edit(|sprite| sprite.color = Color::srgba(1.0, 1.0, 1.0, shown));
        }
    }

    let Some(scope) = scope.get() else { return };
    let mut used: Vec<usize> = tracks.iter().map(|(_, track, ..)| track.slot).collect();
    for (fighter, play, kin) in &fighters {
        let Some(beats) = play.spec.beats.as_ref() else { continue };
        // The move goes on after its last note, and can be held there: its
        // track has closed and does not open again.
        if is_over(play) || tracks.iter().any(|(_, track, ..)| track.fighter == fighter && track.instance == play.instance) {
            continue;
        }
        let (Some(slot), Some(at)) = ((0..RIFF_VIEWS).find(|slot| !used.contains(slot)), placed(fighter, kin, play)) else { continue };
        used.push(slot);
        let layer = RenderLayers::layer(RIFF_RENDER_LAYER + slot);
        let image = images.add(picture());
        let camera = commands
            .spawn_in_session(scope, (
                Name::new("riff camera"),
                Camera3d::default(),
                Camera { order: -20 - slot as isize, clear_color: ClearColorConfig::Custom(Color::NONE), ..default() },
                Msaa::Off,
                RenderTarget::Image(ImageRenderTarget::from(image.clone())),
                Projection::Perspective(PerspectiveProjection {
                    fov: FIELD_OF_VIEW.to_radians(),
                    near: 0.1,
                    far: 120.0,
                    ..default()
                }),
                Tonemapping::None,
                AmbientLight { color: Color::srgb(1.0, 0.94, 0.86), brightness: 420.0, ..default() },
                camera_place(),
                layer.clone(),
            ))
            .id();
        let light = commands
            .spawn_in_session(scope, (
                Name::new("riff light"),
                DirectionalLight { illuminance: 6200.0, color: Color::srgb(1.0, 0.95, 0.86), ..default() },
                Transform::from_xyz(-3.0, 9.0, 6.0).looking_at(Vec3::new(0.0, 0.0, -4.0), Vec3::Y),
                layer.clone(),
            ))
            .id();
        let picture = commands
            .spawn_in_session(scope, (
                Name::new("riff track picture"),
                picture_in_the_world(image, 2.0 * ground(play).1),
                Transform::from_translation(at),
            ))
            .id();
        if let Some(room) = rooms.of(fighter) {
            commands.entity(picture).insert(InRoomInstance(room));
        }
        let chart = Arc::new(chart_of(play.spec.id.as_str(), beats, play.spec.duration_s));
        commands.spawn_in_session(scope, (
            RiffTrack { fighter, instance: play.instance, slot, played: 0, age: 0.0, gone: None, picture, parts: [camera, light] },
            Name::new("riff note highway"),
            HighwayTrack::new(chart),
            HighwayClock(f64::from(play.t)),
            HighwayLook { speed: SPEED, length: LENGTH, hit_lights: false, ..default() },
            layer,
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The 2.5D view draws a `WorldSprite` in the color of its prepared frame,
    /// and the flat view draws the `Sprite`: the fade must reach both.
    #[test]
    fn each_world_renderer_sees_the_picture_fade_in() {
        use ambition_platformer2d::render::rendering::WorldSprite;

        let mut app = App::new();
        let picture = app.world_mut().spawn(picture_in_the_world(Handle::default(), 184.0)).id();
        assert!(app.world().get::<WorldSprite>(picture).is_some());
        app.add_systems(Update, |mut rasters: Query<WorldSpriteRaster>| {
            for mut raster in &mut rasters {
                raster.edit(|sprite| sprite.color = Color::WHITE);
            }
        });
        app.update();
        assert_eq!(app.world().get::<PreparedSpriteFrame>(picture).unwrap().raster.color, Color::WHITE);
        assert_eq!(app.world().get::<Sprite>(picture).unwrap().color, Color::WHITE);
    }

    /// The lanes at the strike line are as wide as the ground that the move
    /// hits, and the track goes up and narrows into the background.
    #[test]
    fn the_near_end_is_the_ground_that_is_hit() {
        let (height, up) = size_and_place(184.0);
        let at = |x: f32, z: f32| in_the_picture(Vec3::new(x, 0.0, z)) * height + Vec2::Y * up;
        assert!((at(2.5, 0.0) - Vec2::new(92.0, 0.0)).length() < 1e-2, "{}", at(2.5, 0.0));
        let far = at(2.5, -LENGTH);
        assert!(far.y > 60.0 && far.x < 30.0, "{far}");
    }

    /// A move with one note at 0.1 s, and a long end after it.
    fn riff() -> MovePlayback {
        use ambition_platformer2d::entity_catalog::{ChargeGesture, ClipBinding, EffectRef, MoveBeat, MoveSpec};
        MovePlayback::new(
            MoveSpec {
                display_name: None,
                id: "solo".into(),
                clip: ClipBinding { clip: "solo".into(), fallbacks: vec![] },
                duration_s: 2.0,
                windows: vec![],
                events: vec![],
                gates: default(),
                start_impulse: None,
                charge_mult: 1.0,
                move_charge: None,
                charge_gesture: ChargeGesture::Smash,
                repeat: None,
                landing_lag_s: None,
                autocancel_after_s: None,
                sprite_spin_hz: None,
                equips: None,
                shot_damage: None,
                beats: Some(MoveBeats { window_s: 0.05, guard_s: 0.05, beats: vec![MoveBeat { at_s: 0.1, lane: 0, on_time: EffectRef::new("none"), cue: None }] }),
                flow: None,
                source_motion: None,
            },
            1.0,
        )
    }

    /// Two live rooms, and a fighter in the second one that plays a riff.
    fn a_riff_in_the_second_room() -> (App, Entity, LiveRoomInstance) {
        use ambition_platformer2d::platformer::lifecycle::{insert_live_room_component, spawn_live_room};
        let room = || RoomGeometry(ambition_platformer2d::engine_core::World::new("stage", Vec2::splat(800.0), Vec2::splat(40.0), Vec::new()));
        let mut app = App::new();
        app.init_resource::<Time>().init_resource::<Assets<Image>>().add_message::<HighwayEvent>().add_systems(Update, show_the_riffs);
        insert_live_room_component(app.world_mut(), room());
        let second = LiveRoomInstance::ACTIVATION.next();
        spawn_live_room(app.world_mut(), second, room());
        let fighter = app.world_mut().spawn((riff(), BodyKinematics::default(), InRoomInstance(second))).id();
        (app, fighter, second)
    }

    fn tracks(app: &mut App) -> usize {
        app.world_mut().query::<&RiffTrack>().iter(app.world()).count()
    }

    /// The picture is a thing in the fighter's room, so only the views of that
    /// room draw it. It is not a room.
    #[test]
    fn the_picture_is_in_the_room_of_its_fighter() {
        let (mut app, _, second) = a_riff_in_the_second_room();
        app.update();
        let world = app.world_mut();
        let picture = world.query::<&RiffTrack>().single(world).expect("the riff has a track").picture;
        assert_eq!(world.get::<InRoomInstance>(picture).map(|stamp| stamp.0), Some(second));
        assert!(world.get::<LiveRoomInstance>(picture).is_none(), "the picture is a third room");
    }

    /// The track closes after the last note. A move that is held there (a hit
    /// stops the clock) does not open it again.
    #[test]
    fn a_track_that_closed_stays_closed_while_its_move_goes_on() {
        let (mut app, fighter, _) = a_riff_in_the_second_room();
        app.update();
        assert_eq!(tracks(&mut app), 1, "control: the riff has a track");
        app.world_mut().get_mut::<MovePlayback>(fighter).unwrap().t = 1.0;
        for step in 0..60 {
            app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_millis(50));
            app.update();
            assert!(step < 10 || tracks(&mut app) == 0, "a track opened again at step {step}");
        }
    }
}
