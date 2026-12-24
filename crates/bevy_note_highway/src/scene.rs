//! The track as drawn: what is on it at the clock's time, and the fire of
//! what was hit.

use bevy::camera::visibility::RenderLayers;
use bevy::math::Affine2;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy_note_highway_core::{Note, NoteKind, NoteState, RunEvent, MAX_LANES};

use crate::geometry::{lane_x, GemShape};
use crate::kit::{Kit, FORMS, NEAR_END};
use crate::{Highway, HighwayTrack, HighwayClock, HighwayEvent, HighwayLook, HighwayPart, HighwayStep, HighwaySystems, NoteStyle};

/// Seconds that the light takes up the track when the quasar power starts.
const SURGE: f32 = 0.6;
/// Seconds that the star colour takes to go back down when it ends.
const EBB: f32 = 0.45;
/// The fountains beside the rails: how far up the track each pair is. The
/// light starts them as it goes by.
const FOUNTAINS: [f32; 4] = [2.5, 8.0, 14.5, 22.0];
const FOUNTAIN_SECONDS: f32 = 0.5;
/// Seconds that a flash of lightning stays the same.
const BOLT_SECONDS: f32 = 0.055;
/// Lumens of a hit's light at its brightest.
const HIT_LIGHT: f32 = 220_000.0;
const REST_LIGHT: f32 = 0.0;

pub(crate) fn build(app: &mut App) {
    app.add_systems(
        Update,
        (show_the_runs, build_tracks, feel, start_fires, (scroll, press_targets, burn))
            .chain()
            .in_set(HighwaySystems::Draw)
            // A headless host has no meshes: its tracks play and draw nothing.
            .run_if(resource_exists::<Assets<Mesh>>.and_then(resource_exists::<Assets<StandardMaterial>>).and_then(resource_exists::<Assets<Image>>)),
    );
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Piece {
    Gem { note: usize, lane: usize },
    Glow { note: usize, lane: usize },
    Quasar { note: usize, lane: usize },
    Tail { note: usize, lane: usize },
    Beat(usize),
}

/// The parts of a track that come and go.
#[derive(Component, Default)]
struct Pieces(HashMap<Piece, Entity>);

/// A fret target's moving button, and how it stands.
#[derive(Component)]
struct Button {
    highway: Entity,
    lane: usize,
    /// 0 is up and 1 is down.
    down: f32,
    /// A hit throws the button up; this falls to 0.
    kick: f32,
}

#[derive(Component)]
struct HitLight {
    highway: Entity,
    lane: usize,
}

/// How the track feels: what is left of the things that happened to it.
#[derive(Component, Default)]
struct Mood {
    /// The quasar power, from 0 when it is off to 1 when it is on.
    star: f32,
    was_star: bool,
    /// How much of the track has the star colour, from the fret targets.
    front: f32,
    /// Seconds since the quasar power started, while it has effects to start.
    surge: Option<f32>,
    /// A miss, from 1 down to 0.
    miss: f32,
}

/// The quasar power's streaks. They cover the track as far as its front.
#[derive(Component)]
struct Current(Entity);

/// The light that goes up the track.
#[derive(Component)]
struct Wave(Entity);

/// Lightning along a rail.
#[derive(Component)]
struct Bolt {
    highway: Entity,
    side: f32,
}

/// A fire or a spark, which burns out.
#[derive(Component)]
struct Fire {
    look: FireLook,
    lane: usize,
    age: f32,
    life: f32,
    size: f32,
    velocity: Vec3,
    /// Which of its shapes a flame has. A negative width turns it over.
    form: usize,
    turned: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum FireLook {
    Flame,
    Glow,
    Ring,
    Spark,
    /// A splinter of a broken crystal.
    Splinter,
}

/// Each run writes the track that is drawn for it.
fn show_the_runs(mut commands: Commands, mut runs: Query<(Entity, &Highway, &HighwayClock, Option<&mut HighwayTrack>)>) {
    for (entity, highway, clock, track) in &mut runs {
        if let Some(mut track) = track {
            track.follow(&highway.run, clock.0);
        } else {
            let mut track = HighwayTrack::new(highway.run.chart().clone());
            track.follow(&highway.run, clock.0);
            commands.entity(entity).insert(track);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn build_tracks(
    mut commands: Commands,
    highways: Query<(Entity, &HighwayTrack, &HighwayLook, Option<&RenderLayers>), Without<Kit>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    for (highway, track, look, layers) in &highways {
        let lanes = track.chart.lanes;
        let layers = layers.cloned().unwrap_or_default();
        let kit = Kit::new(look, lanes, &mut meshes, &mut materials, &mut images);
        commands.entity(highway).with_children(|parts| {
            parts.spawn((HighwayPart, Mesh3d(kit.board.clone()), MeshMaterial3d(kit.board_material.clone()), layers.clone()));
            for mesh in [&kit.lines, &kit.rails] {
                parts.spawn((HighwayPart, Mesh3d(mesh.clone()), MeshMaterial3d(kit.rail_material.clone()), layers.clone()));
            }
            let above = |y: f32| Transform::from_xyz(0.0, y, 0.0);
            parts.spawn((HighwayPart, Current(highway), Mesh3d(kit.board.clone()), MeshMaterial3d(kit.current.clone()), above(0.006), layers.clone()));
            parts.spawn((HighwayPart, Mesh3d(kit.rail_lights.clone()), MeshMaterial3d(kit.rail_light.clone()), layers.clone()));
            let bar = above(0.02).with_scale(Vec3::new(lanes as f32, 1.0, 0.16));
            parts.spawn((HighwayPart, Mesh3d(kit.plate.clone()), MeshMaterial3d(kit.strike.clone()), bar, layers.clone()));
            parts.spawn((HighwayPart, Wave(highway), Mesh3d(kit.plate.clone()), MeshMaterial3d(kit.wave.clone()), above(0.03), Visibility::Hidden, layers.clone()));
            for side in [-1.0, 1.0] {
                let rail = Transform::from_xyz(side * (lanes as f32 * 0.5 + 0.08), 0.2, 0.0);
                let bolt = Bolt { highway, side };
                parts.spawn((HighwayPart, bolt, Mesh3d(kit.bolts[0].clone()), MeshMaterial3d(kit.bolt.clone()), rail, Visibility::Hidden, layers.clone()));
            }
            for (lane, art) in kit.lanes.iter().enumerate() {
                let at = Vec3::X * lane_x(lane, lanes);
                let ring = kit.gem.at(1.0).expect("a whole gem has a material").clone();
                parts.spawn((HighwayPart, Mesh3d(kit.targets[lane].clone()), MeshMaterial3d(ring), Transform::from_translation(at), layers.clone()));
                parts.spawn((HighwayPart, Mesh3d(kit.lane_light.clone()), MeshMaterial3d(art.light.clone()), Transform::from_translation(at), layers.clone()));
                parts.spawn((
                    HighwayPart,
                    Button { highway, lane, down: 0.0, kick: 0.0 },
                    Mesh3d(kit.button.clone()),
                    MeshMaterial3d(art.button.clone()),
                    Transform::from_translation(at),
                    layers.clone(),
                ));
                if look.hit_lights {
                    parts.spawn((
                        HitLight { highway, lane },
                        PointLight { color: look.lanes[lane % look.lanes.len()], intensity: REST_LIGHT, range: 7.0, ..default() },
                        Transform::from_translation(at + Vec3::new(0.0, 1.1, 0.25)),
                        layers.clone(),
                    ));
                }
            }
        });
        commands.entity(highway).insert((kit, Pieces::default(), Mood::default()));
    }
}

/// How visible a thing at `z` is: it comes in at the far end.
fn visible_at(z: f32, length: f32) -> f32 {
    let far = ((z + length) / (length * 0.4)).clamp(0.0, 1.0);
    let near = ((NEAR_END - z) / 0.7).clamp(0.0, 1.0);
    far.min(near)
}

fn gem_shape(note: &Note) -> GemShape {
    match (note.star, note.kind) {
        (true, _) => GemShape::Star,
        (false, NoteKind::HammerOn) => GemShape::HammerOn,
        (false, NoteKind::Strum) => GemShape::Strum,
    }
}

/// What to draw for one piece now.
struct Drawn {
    mesh: Handle<Mesh>,
    material: Handle<StandardMaterial>,
    at: Transform,
}

/// Put every piece where the clock's time has it; make those that come in and
/// remove those that are gone.
#[allow(clippy::type_complexity)]
fn scroll(
    mut commands: Commands,
    mut highways: Query<(Entity, &HighwayTrack, &HighwayClock, &HighwayLook, &Kit, &Mood, &mut Pieces, Option<&RenderLayers>)>,
    mut drawn: Query<(&mut Transform, &mut Mesh3d, &mut MeshMaterial3d<StandardMaterial>)>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    for (highway, track, clock, look, kit, mood, mut pieces, layers) in &mut highways {
        let now = clock.0;
        if let Some(mut board) = materials.get_mut(&kit.board_material) {
            board.uv_transform = Affine2::from_scale_angle_translation(
                Vec2::new(1.0, 1.0 / look.board_repeat),
                0.0,
                Vec2::new(0.0, (now * f64::from(look.speed) / f64::from(look.board_repeat)).rem_euclid(1.0) as f32),
            );
        }
        let mut wanted = laid_out(track, now, look, kit, mood.front);
        pieces.0.retain(|piece, entity| match (wanted.remove(piece), drawn.get_mut(*entity)) {
            (Some(next), Ok((mut at, mut mesh, mut material))) => {
                *at = next.at;
                if mesh.0 != next.mesh {
                    mesh.0 = next.mesh;
                }
                if material.0 != next.material {
                    material.0 = next.material;
                }
                true
            }
            _ => {
                commands.entity(*entity).try_despawn();
                false
            }
        });
        for (piece, next) in wanted {
            let entity = commands
                .spawn((HighwayPart, Mesh3d(next.mesh), MeshMaterial3d(next.material), next.at, layers.cloned().unwrap_or_default(), ChildOf(highway)))
                .id();
            pieces.0.insert(piece, entity);
        }
    }
}

/// `front` is how much of the track has the star colour. A note changes as the
/// front goes by it.
fn laid_out(track: &HighwayTrack, now: f64, look: &HighwayLook, kit: &Kit, front: f32) -> HashMap<Piece, Drawn> {
    let chart = &track.chart;
    let z_at = |time: f64| ((now - time) * f64::from(look.speed)) as f32;
    let from = now - f64::from(NEAR_END / look.speed);
    let to = now + f64::from(look.length / look.speed);
    let mut pieces = HashMap::default();
    for index in chart.beats_between(from, to) {
        let beat = chart.beats[index];
        let z = z_at(beat.time);
        let Some(material) = kit.line.at(visible_at(z, look.length) * if beat.bar { 0.8 } else { 0.3 }) else { continue };
        let deep = if beat.bar { 0.1 } else { 0.05 };
        let at = Transform::from_xyz(0.0, 0.008, z).with_scale(Vec3::new(chart.lanes as f32, 1.0, deep));
        pieces.insert(Piece::Beat(index), Drawn { mesh: kit.plate.clone(), material: material.clone(), at });
    }
    for index in chart.notes_between(from, to) {
        let note = &chart.notes[index];
        let state = track.notes[index];
        let z = z_at(note.time);
        let star = front > 0.0 && -z <= front * look.length;
        for lane in note.lanes() {
            let art = match state {
                NoteState::Missed | NoteState::Dropped => &kit.dead,
                _ if star => &kit.star,
                _ => &kit.lanes[lane],
            };
            let gems = match state {
                NoteState::Missed => &kit.dead_gems[lane],
                _ if star => &kit.star_gems[lane],
                _ => &kit.gems[lane],
            };
            let x = lane_x(lane, chart.lanes);
            if matches!(state, NoteState::Ahead | NoteState::Missed) {
                if let Some(material) = kit.gem.at(visible_at(z, look.length)) {
                    let mut at = Transform::from_xyz(x, 0.0, z);
                    if note.star && state == NoteState::Ahead {
                        let turn = now as f32 * 3.2 + lane as f32;
                        match kit.style {
                            NoteStyle::Classic => at.rotate_y(turn),
                            // The crystal keeps the outline of its socket, and its disc turns.
                            NoteStyle::Prism => {
                                let tilt = Quat::from_euler(EulerRot::XZY, 0.30, 0.22, turn * 1.6);
                                let around = Transform::from_xyz(x, 0.30, z).with_rotation(tilt);
                                if let Some(light) = art.glow.at(visible_at(z, look.length)) {
                                    pieces.insert(Piece::Quasar { note: index, lane }, Drawn { mesh: kit.quasar.clone(), material: light.clone(), at: around });
                                }
                            }
                        }
                    }
                    if state == NoteState::Ahead {
                        let strong = if note.star { 0.8 + 0.2 * (now as f32 * 9.0).sin() } else { 0.75 };
                        if let Some(glow) = art.glow.at(strong * visible_at(z, look.length)) {
                            let under = Transform::from_xyz(x, 0.022, z).with_scale(Vec3::splat(if note.star { 2.7 } else { 2.2 }));
                            pieces.insert(Piece::Glow { note: index, lane }, Drawn { mesh: kit.plate.clone(), material: glow.clone(), at: under });
                        }
                    }
                    pieces.insert(Piece::Gem { note: index, lane }, Drawn { mesh: gems[&gem_shape(note)].clone(), material: material.clone(), at });
                }
            }
            if note.sustain > 0.0 && state != NoteState::Hit {
                let held = state == NoteState::Held;
                let near = if held { z.min(0.0) } else { z.min(NEAR_END) };
                let far = z_at(note.end()).max(-look.length);
                if near - far > 0.01 {
                    let clipped = z_at(note.end()) < -look.length * 0.6;
                    let flicker = if held { 1.25 + 0.25 * (now * 47.0).sin() as f32 } else { 1.0 };
                    let at = Transform::from_xyz(x, 0.0, near).with_scale(Vec3::new(flicker, 1.0, near - far));
                    let mesh = if clipped { &art.fading_tail } else { &art.tail };
                    let material = if held { &kit.held_tail } else { &kit.tail };
                    pieces.insert(Piece::Tail { note: index, lane }, Drawn { mesh: mesh.clone(), material: material.clone(), at });
                }
            }
        }
    }
    pieces
}

/// The buttons follow the performer's fingers, and light when pressed.
fn press_targets(
    (time, step): (Res<Time>, Res<HighwayStep>),
    highways: Query<(&HighwayTrack, &Kit, &HighwayLook)>,
    mut buttons: Query<(&mut Button, &mut Transform)>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let dt = step.seconds(&time);
    for (mut button, mut transform) in &mut buttons {
        let Ok((track, kit, look)) = highways.get(button.highway) else { continue };
        let pressed = track.down[button.lane];
        let rate = if pressed { 40.0 } else { 14.0 };
        let toward = f32::from(u8::from(pressed));
        button.down += (toward - button.down) * (1.0 - (-rate * dt).exp());
        button.kick *= (-11.0 * dt).exp();
        transform.translation.y = 0.07 - 0.09 * button.down + 0.16 * button.kick;
        if let Some(mut material) = materials.get_mut(&kit.lanes[button.lane].button) {
            material.emissive = material.base_color.to_linear() * (1.4 * button.down + 2.4 * button.kick);
        }
        if let Some(mut light) = materials.get_mut(&kit.lanes[button.lane].light) {
            let color = if track.star { look.star } else { look.lanes[button.lane % look.lanes.len()] };
            light.base_color = Color::from(color.to_linear() * (0.26 * button.down + 0.5 * button.kick));
        }
    }
}

fn look_length(looks: &Query<&HighwayLook>, highway: Entity) -> f32 {
    looks.get(highway).map_or(1.0, |look| look.length)
}

/// A hit lights a fire at each of its lanes; a held note keeps one burning.
#[allow(clippy::too_many_arguments)]
fn start_fires(
    mut commands: Commands,
    (time, step): (Res<Time>, Res<HighwayStep>),
    mut events: MessageReader<HighwayEvent>,
    highways: Query<(Entity, &HighwayTrack, &HighwayClock, &Mood, Option<&RenderLayers>)>,
    looks: Query<&HighwayLook>,
    mut buttons: Query<&mut Button>,
    mut embers: Local<f32>,
    mut serial: Local<u32>,
) {
    let mut lit: Vec<(Entity, usize, bool)> = Vec::new();
    let mut phrases: Vec<(Entity, usize)> = Vec::new();
    for HighwayEvent { highway, event } in events.read() {
        let Ok((_, track, ..)) = highways.get(*highway) else { continue };
        let chart = &track.chart;
        match event {
            RunEvent::Hit { note } => lit.extend(chart.notes[*note].lanes().map(|lane| (*highway, lane, true))),
            // Every target answers a whole star phrase.
            RunEvent::StarPhrase => phrases.extend((0..chart.lanes).map(|lane| (*highway, lane))),
            _ => {}
        }
    }
    let mut fountains: Vec<(Entity, Vec3)> = Vec::new();
    let mut erupts: Vec<(Entity, usize)> = Vec::new();
    for (highway, track, _, mood, _) in &highways {
        if mood.surge == Some(0.0) {
            erupts.extend((0..track.chart.lanes).map(|lane| (highway, lane)));
        }
    }
    *embers += step.seconds(&time);
    if *embers > 0.04 {
        *embers = 0.0;
        for (highway, track, clock, mood, _) in &highways {
            for far in FOUNTAINS {
                let since = mood.surge.map_or(-1.0, |age| age - far / look_length(&looks, highway) * SURGE);
                if (0.0..FOUNTAIN_SECONDS).contains(&since) {
                    let side = track.chart.lanes as f32 * 0.5 + 0.45;
                    fountains.extend([-side, side].map(|x| (highway, Vec3::new(x, 0.0, -far))));
                }
            }
            let chart = &track.chart;
            for note in chart.notes_between(clock.0, clock.0).filter(|note| track.notes[*note] == NoteState::Held) {
                lit.extend(chart.notes[note].lanes().map(|lane| (highway, lane, false)));
            }
        }
    }
    for mut button in &mut buttons {
        if lit.contains(&(button.highway, button.lane, true)) || phrases.contains(&(button.highway, button.lane)) || erupts.contains(&(button.highway, button.lane)) {
            button.kick = 1.0;
        }
    }
    let mut chance = || {
        *serial = serial.wrapping_add(1);
        (*serial as f32 * 0.618_034).fract()
    };
    let mut fires: Vec<(Entity, Fire, Vec3)> = Vec::new();
    let mut fire = |highway, lane, look, life, size, at: Vec3, velocity, pick: f32| {
        let form = (pick * FORMS as f32) as usize % FORMS;
        let turned = (pick * 97.0).fract() < 0.5;
        fires.push((highway, Fire { look, lane, age: 0.0, life, size, velocity, form, turned }, at));
    };
    let place = |highway: Entity, lane: usize| {
        highways.get(highway).map(|(_, track, ..)| Vec3::new(lane_x(lane, track.chart.lanes), 0.12, 0.0)).unwrap_or_default()
    };
    for (highway, lane) in phrases {
        let at = place(highway, lane);
        fire(highway, lane, FireLook::Ring, 0.55, 3.4, at, Vec3::ZERO, 0.0);
        for _ in 0..7 {
            let velocity = Vec3::new(chance() * 3.0 - 1.5, 4.5 + 3.5 * chance(), chance() * 2.0 - 1.0);
            fire(highway, lane, FireLook::Spark, 0.5 + 0.35 * chance(), 0.13, at, velocity, 0.0);
        }
    }
    // The quasar power starts: every target erupts, and the fountains go off up
    // the track.
    for (highway, lane) in erupts {
        let at = place(highway, lane);
        fire(highway, lane, FireLook::Flame, 0.55, 1.7, at, Vec3::ZERO, chance());
        fire(highway, lane, FireLook::Flame, 0.42, 1.25, at + Vec3::Z * 0.08, Vec3::ZERO, chance());
        fire(highway, lane, FireLook::Glow, 0.50, 3.2, at, Vec3::ZERO, 0.0);
        fire(highway, lane, FireLook::Ring, 0.60, 4.0, at, Vec3::ZERO, 0.0);
    }
    for (highway, at) in fountains {
        for _ in 0..5 {
            let velocity = Vec3::new(chance() * 2.2 - 1.1, 7.0 + 4.5 * chance(), chance() * 1.6 - 0.8);
            fire(highway, 0, FireLook::Spark, 0.55 + 0.35 * chance(), 0.17, at + velocity * 0.04 * chance(), velocity, chance());
        }
    }
    for (highway, lane, hit) in lit {
        let at = place(highway, lane);
        let aside = Vec3::X * (chance() * 0.3 - 0.15);
        if hit {
            fire(highway, lane, FireLook::Flame, 0.32, 1.15, at, Vec3::ZERO, chance());
            fire(highway, lane, FireLook::Flame, 0.22, 0.8, at + aside + Vec3::Z * 0.08, Vec3::ZERO, chance());
            fire(highway, lane, FireLook::Glow, 0.28, 2.5, at, Vec3::ZERO, 0.0);
            fire(highway, lane, FireLook::Ring, 0.30, 1.9, at, Vec3::ZERO, 0.0);
        } else {
            fire(highway, lane, FireLook::Flame, 0.16, 0.55 + 0.35 * chance(), at + aside, Vec3::ZERO, chance());
            fire(highway, lane, FireLook::Glow, 0.10, 1.8, at, Vec3::ZERO, 0.0);
        }
        // A crystal breaks where a button burns.
        let breaks = looks.get(highway).is_ok_and(|look| look.style == NoteStyle::Prism);
        if breaks {
            for _ in 0..if hit { 9 } else { 1 } {
                let angle = chance() * std::f32::consts::TAU;
                let velocity = Vec3::new(angle.sin() * 3.0, 3.6 + 3.6 * chance(), angle.cos() * 2.0 + 0.8);
                fire(highway, lane, FireLook::Splinter, 0.45 + 0.30 * chance(), 0.16 + 0.16 * chance(), at + velocity * 0.03, velocity, chance());
            }
        }
        for _ in 0..if breaks { 1 } else if hit { 6 } else { 2 } {
            let angle = chance() * std::f32::consts::TAU;
            let velocity = Vec3::new(angle.sin() * 2.4, 3.2 + 3.0 * chance(), angle.cos() * 1.2);
            fire(highway, lane, FireLook::Spark, 0.3 + 0.25 * chance(), 0.10, at, velocity, chance());
        }
    }
    for (highway, fire, at) in fires {
        let layers = highways.get(highway).ok().and_then(|(.., layers)| layers).cloned().unwrap_or_default();
        commands.spawn((HighwayPart, fire, Transform::from_translation(at).with_scale(Vec3::ZERO), Visibility::default(), layers, ChildOf(highway)));
    }
}

/// The board, the rails and the quasar power follow the run.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn feel(
    (time, step): (Res<Time>, Res<HighwayStep>),
    mut events: MessageReader<HighwayEvent>,
    mut highways: Query<(Entity, &HighwayTrack, &HighwayClock, &HighwayLook, &Kit, &mut Mood)>,
    mut waves: Query<(&Wave, &mut Transform, &mut Visibility), (Without<Bolt>, Without<Current>)>,
    mut currents: Query<(&Current, &mut Transform), Without<Bolt>>,
    mut bolts: Query<(&Bolt, &mut Transform, &mut Visibility, &mut Mesh3d)>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut elapsed: Local<f32>,
) {
    let dt = step.seconds(&time);
    *elapsed += dt;
    let missed: Vec<Entity> = events.read().filter(|event| matches!(event.event, RunEvent::Missed { .. })).map(|event| event.highway).collect();
    for (highway, track, clock, look, kit, mut mood) in &mut highways {
        let star = track.star;
        if star && !mood.was_star {
            mood.surge = Some(0.0);
        }
        mood.was_star = star;
        mood.surge = mood.surge.map(|age| age + dt).filter(|age| *age < SURGE + FOUNTAIN_SECONDS);
        mood.front = (mood.front + if star { dt / SURGE } else { -dt / EBB }).clamp(0.0, 1.0);
        mood.miss = if missed.contains(&highway) { 1.0 } else { mood.miss * (-7.0 * dt).exp() };
        let rate = if star { 5.0 } else { 2.5 };
        mood.star += (f32::from(u8::from(star)) - mood.star) * (1.0 - (-rate * dt).exp());
        // How far the surge is, and how bright: 1 at its start.
        let surge = mood.surge.map_or(0.0, |age| (1.0 - age / SURGE).max(0.0));
        let pulse = (1.0 - track.chart.beat_phase(clock.0)).powi(2);
        let star_color = look.star.to_linear();
        let mut paint = |material: &Handle<StandardMaterial>, color: LinearRgba| {
            if let Some(mut material) = materials.get_mut(material) {
                material.base_color = Color::from(color.with_alpha(1.0));
            }
        };
        let calm = LinearRgba::WHITE;
        let board = calm.mix(&(star_color * 1.6), 0.42 * mood.star).mix(&LinearRgba::rgb(3.2, 0.25, 0.2), 0.7 * mood.miss);
        paint(&kit.board_material, board);
        let multiplier = look.multipliers[(track.multiplier.max(1) as usize - 1).min(3)].to_linear();
        let rail = multiplier.mix(&star_color, mood.star) * (0.75 + 0.55 * pulse + 1.6 * surge) * (1.0 - 0.8 * mood.miss);
        paint(&kit.rail_light, rail);
        paint(&kit.strike, LinearRgba::WHITE.mix(&star_color, mood.star) * (0.16 + 0.22 * pulse + 0.8 * surge));
        paint(&kit.current, star_color * (0.55 + 0.35 * pulse + 0.9 * surge));
        paint(&kit.wave, star_color.mix(&LinearRgba::WHITE, 0.35) * (2.4 * surge.sqrt()));
        paint(&kit.bolt, LinearRgba::WHITE * (0.55 + 0.45 * pulse + 0.8 * surge));
        if let Some(mut current) = materials.get_mut(&kit.current) {
            let along = (clock.0 * f64::from(look.speed) * 1.9 / 9.0).rem_euclid(1.0) as f32;
            // The streaks keep their length while their mesh grows.
            current.uv_transform = Affine2::from_scale_angle_translation(Vec2::new(1.0, mood.front / 9.0), 0.0, Vec2::new(0.0, along));
        }
        for (_, mut at) in currents.iter_mut().filter(|(current, _)| current.0 == highway) {
            at.scale.z = mood.front.max(0.001);
        }
        for (_, mut at, mut visibility) in waves.iter_mut().filter(|(wave, ..)| wave.0 == highway) {
            let up = 1.0 - surge;
            at.translation.z = -look.length * up;
            at.scale = Vec3::new(track.chart.lanes as f32 + 0.4, 1.0, 4.0 + 8.0 * up);
            visibility.set_if_neq(if surge > 0.0 { Visibility::Inherited } else { Visibility::Hidden });
        }
        for (bolt, mut at, mut visibility, mut mesh) in bolts.iter_mut().filter(|(bolt, ..)| bolt.highway == highway) {
            let flash = (*elapsed / BOLT_SECONDS) as u32 + if bolt.side > 0.0 { 1000 } else { 0 };
            let pick = (flash as f32 * 0.618_034).fract();
            let form = &kit.bolts[(pick * FORMS as f32) as usize % FORMS];
            if mesh.0 != *form {
                mesh.0 = form.clone();
            }
            at.scale.x = if (pick * 31.0).fract() < 0.5 { 1.0 } else { -1.0 };
            // Always at the start, then on each beat.
            let on = star && (surge > 0.0 || pulse > 0.5 || pick < 0.08);
            visibility.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
        }
    }
}

/// Fires grow, move and burn out. Each lane's light is as bright as the
/// youngest fire in it.
#[allow(clippy::type_complexity)]
fn burn(
    mut commands: Commands,
    (time, step): (Res<Time>, Res<HighwayStep>),
    highways: Query<(&HighwayTrack, &Kit)>,
    mut fires: Query<(Entity, &mut Fire, &mut Transform, &ChildOf, Option<&Mesh3d>, Option<&mut MeshMaterial3d<StandardMaterial>>)>,
    mut lights: Query<(&HitLight, &mut PointLight)>,
) {
    let dt = step.seconds(&time);
    let mut bright: HashMap<Entity, [f32; MAX_LANES]> = HashMap::default();
    for (entity, mut fire, mut transform, parent, mesh, material) in &mut fires {
        fire.age += dt;
        let t = fire.age / fire.life;
        let Ok((track, kit)) = highways.get(parent.parent()) else { continue };
        if t >= 1.0 {
            commands.entity(entity).try_despawn();
            continue;
        }
        let star = track.star;
        let art = if star { &kit.star } else { &kit.lanes[fire.lane] };
        let flame = match kit.style {
            NoteStyle::Prism => &art.blade,
            NoteStyle::Classic if star => &kit.star_flame[fire.form],
            NoteStyle::Classic => &kit.flame[fire.form],
        };
        let left = 1.0 - t;
        let (shape, fade) = match fire.look {
            FireLook::Flame => {
                let grown = 1.0 - (1.0 - t).powi(3);
                let (wide, high) = match kit.style {
                    NoteStyle::Prism => (0.95 - 0.7 * t, 1.0 + 0.9 * grown),
                    NoteStyle::Classic => (1.65 - 0.5 * t, 0.7 + 0.8 * grown),
                };
                transform.scale = Vec3::new(if fire.turned { -wide } else { wide }, high, 1.0) * fire.size;
                transform.rotation = Quat::from_rotation_x(-0.25);
                (&kit.upright, flame.at(left.sqrt()))
            }
            FireLook::Glow => {
                transform.scale = Vec3::splat(fire.size * (0.6 + 0.4 * t));
                let light = &mut bright.entry(parent.parent()).or_default()[fire.lane];
                *light = light.max(left);
                (&kit.plate, art.glow.at(left))
            }
            FireLook::Ring => {
                transform.scale = Vec3::splat(fire.size * (0.35 + 0.65 * (1.0 - left * left)));
                // A shape of light takes the plain light, and a plate its picture.
                match kit.style {
                    NoteStyle::Prism => (&kit.ring, art.glow.at(left)),
                    NoteStyle::Classic => (&kit.ring, art.ring.at(left)),
                }
            }
            FireLook::Splinter => {
                transform.scale = Vec3::splat(fire.size * left.sqrt());
                let axis = Vec3::new(fire.velocity.z, 1.5, fire.velocity.x).normalize_or(Vec3::Y);
                transform.rotate(Quat::from_axis_angle(axis, 11.0 * dt));
                transform.translation += fire.velocity * dt;
                fire.velocity.y -= 15.0 * dt;
                (&art.splinter, kit.gem.at(1.0))
            }
            FireLook::Spark => {
                // A streak along its flight.
                let speed = fire.velocity.truncate().length();
                transform.scale = Vec3::new(0.7, 0.8 + 0.28 * speed, 1.0) * fire.size * left.sqrt();
                transform.rotation = Quat::from_rotation_z((-fire.velocity.x).atan2(fire.velocity.y));
                transform.translation += fire.velocity * dt;
                fire.velocity.y -= 14.0 * dt;
                (&kit.upright, flame.at(1.0))
            }
        };
        let Some(fade) = fade else { continue };
        match material {
            Some(mut material) if mesh.is_some() => {
                if material.0 != *fade {
                    material.0 = fade.clone();
                }
            }
            _ => {
                commands.entity(entity).insert((Mesh3d(shape.clone()), MeshMaterial3d(fade.clone())));
            }
        }
    }
    for (light, mut point) in &mut lights {
        let level = bright.get(&light.highway).map_or(0.0, |lanes| lanes[light.lane]);
        let intensity = REST_LIGHT + HIT_LIGHT * level * level;
        if point.intensity != intensity {
            point.intensity = intensity;
        }
    }
}
