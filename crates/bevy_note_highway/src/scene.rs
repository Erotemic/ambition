//! The track as drawn: what is on it at the clock's time, and the fire of
//! what was hit.

use bevy::camera::visibility::RenderLayers;
use bevy::math::Affine2;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy_note_highway_core::{Note, NoteKind, NoteState, RunEvent, MAX_LANES};

use crate::geometry::{lane_x, GemShape};
use crate::kit::{Kit, NEAR_END};
use crate::{Highway, HighwayClock, HighwayEvent, HighwayLook, HighwayStep, HighwaySystems};

/// Lumens of a hit's light at its brightest.
const HIT_LIGHT: f32 = 220_000.0;
const REST_LIGHT: f32 = 0.0;

pub(crate) fn build(app: &mut App) {
    app.add_systems(
        Update,
        (build_tracks, start_fires, (scroll, press_targets, burn).after(start_fires))
            .chain()
            .in_set(HighwaySystems::Draw)
            // A headless host has no meshes: its tracks play and draw nothing.
            .run_if(resource_exists::<Assets<Mesh>>.and_then(resource_exists::<Assets<StandardMaterial>>).and_then(resource_exists::<Assets<Image>>)),
    );
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Piece {
    Gem { note: usize, lane: usize },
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

/// A fire or a spark, which burns out.
#[derive(Component)]
struct Fire {
    look: FireLook,
    lane: usize,
    age: f32,
    life: f32,
    size: f32,
    velocity: Vec3,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum FireLook {
    Flame,
    Glow,
    Spark,
}

#[allow(clippy::too_many_arguments)]
fn build_tracks(
    mut commands: Commands,
    highways: Query<(Entity, &Highway, &HighwayLook, Option<&RenderLayers>), Without<Kit>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    for (highway, track, look, layers) in &highways {
        let lanes = track.run.chart().lanes;
        let layers = layers.cloned().unwrap_or_default();
        let kit = Kit::new(look, lanes, &mut meshes, &mut materials, &mut images);
        commands.entity(highway).with_children(|parts| {
            parts.spawn((Mesh3d(kit.board.clone()), MeshMaterial3d(kit.board_material.clone()), layers.clone()));
            for mesh in [&kit.lines, &kit.rails] {
                parts.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(kit.rail_material.clone()), layers.clone()));
            }
            for (lane, art) in kit.lanes.iter().enumerate() {
                let at = Vec3::X * lane_x(lane, lanes);
                let ring = kit.gem.at(1.0).expect("a whole gem has a material").clone();
                parts.spawn((Mesh3d(art.ring.clone()), MeshMaterial3d(ring), Transform::from_translation(at), layers.clone()));
                parts.spawn((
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
        commands.entity(highway).insert((kit, Pieces::default()));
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
    mut highways: Query<(Entity, &Highway, &HighwayClock, &HighwayLook, &Kit, &mut Pieces, Option<&RenderLayers>)>,
    mut drawn: Query<(&mut Transform, &mut Mesh3d, &mut MeshMaterial3d<StandardMaterial>)>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    for (highway, track, clock, look, kit, mut pieces, layers) in &mut highways {
        let now = clock.0;
        let star = track.run.star_active();
        if let Some(mut board) = materials.get_mut(&kit.board_material) {
            board.uv_transform = Affine2::from_scale_angle_translation(
                Vec2::new(1.0, 1.0 / look.board_repeat),
                0.0,
                Vec2::new(0.0, (now * f64::from(look.speed) / f64::from(look.board_repeat)).rem_euclid(1.0) as f32),
            );
            board.base_color = if star { look.star.lighter(0.25) } else { Color::WHITE };
        }
        let mut wanted = laid_out(track, now, look, kit, star);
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
                .spawn((Mesh3d(next.mesh), MeshMaterial3d(next.material), next.at, layers.cloned().unwrap_or_default(), ChildOf(highway)))
                .id();
            pieces.0.insert(piece, entity);
        }
    }
}

fn laid_out(track: &Highway, now: f64, look: &HighwayLook, kit: &Kit, star: bool) -> HashMap<Piece, Drawn> {
    let run = &track.run;
    let chart = run.chart();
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
        let state = run.state(index);
        let z = z_at(note.time);
        for lane in note.lanes() {
            let art = match state {
                NoteState::Missed => &kit.dead,
                _ if star => &kit.star,
                _ => &kit.lanes[lane],
            };
            let x = lane_x(lane, chart.lanes);
            if matches!(state, NoteState::Ahead | NoteState::Missed) {
                if let Some(material) = kit.gem.at(visible_at(z, look.length)) {
                    let at = Transform::from_xyz(x, 0.0, z);
                    pieces.insert(Piece::Gem { note: index, lane }, Drawn { mesh: art.gems[&gem_shape(note)].clone(), material: material.clone(), at });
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
    highways: Query<(&Highway, &HighwayClock, &Kit)>,
    mut buttons: Query<(&mut Button, &mut Transform)>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let dt = step.seconds(&time);
    for (mut button, mut transform) in &mut buttons {
        let Ok((track, clock, kit)) = highways.get(button.highway) else { continue };
        let pressed = track.run.fingers(clock.0)[button.lane];
        let rate = if pressed { 40.0 } else { 14.0 };
        let toward = f32::from(u8::from(pressed));
        button.down += (toward - button.down) * (1.0 - (-rate * dt).exp());
        button.kick *= (-11.0 * dt).exp();
        transform.translation.y = 0.07 - 0.09 * button.down + 0.16 * button.kick;
        if let Some(mut material) = materials.get_mut(&kit.lanes[button.lane].button) {
            material.emissive = material.base_color.to_linear() * (1.4 * button.down + 2.4 * button.kick);
        }
    }
}

/// A hit lights a fire at each of its lanes; a held note keeps one burning.
#[allow(clippy::too_many_arguments)]
fn start_fires(
    mut commands: Commands,
    (time, step): (Res<Time>, Res<HighwayStep>),
    mut events: MessageReader<HighwayEvent>,
    highways: Query<(Entity, &Highway, &HighwayClock, Option<&RenderLayers>), With<Kit>>,
    mut buttons: Query<&mut Button>,
    mut embers: Local<f32>,
    mut serial: Local<u32>,
) {
    let mut lit: Vec<(Entity, usize, bool)> = Vec::new();
    for HighwayEvent { highway, event } in events.read() {
        if let (RunEvent::Hit { note }, Ok((_, track, ..))) = (event, highways.get(*highway)) {
            lit.extend(track.run.chart().notes[*note].lanes().map(|lane| (*highway, lane, true)));
        }
    }
    *embers += step.seconds(&time);
    if *embers > 0.055 {
        *embers = 0.0;
        for (highway, track, clock, _) in &highways {
            let chart = track.run.chart();
            for note in chart.notes_between(clock.0, clock.0).filter(|note| track.run.state(*note) == NoteState::Held) {
                lit.extend(chart.notes[note].lanes().map(|lane| (highway, lane, false)));
            }
        }
    }
    for mut button in &mut buttons {
        if lit.contains(&(button.highway, button.lane, true)) {
            button.kick = 1.0;
        }
    }
    for (highway, lane, hit) in lit {
        let Ok((_, track, _, layers)) = highways.get(highway) else { continue };
        let at = Vec3::new(lane_x(lane, track.run.chart().lanes), 0.12, 0.0);
        let mut fire = |look, life, size, at: Vec3, velocity| {
            commands.spawn((
                Fire { look, lane, age: 0.0, life, size, velocity },
                Transform::from_translation(at).with_scale(Vec3::ZERO),
                Visibility::default(),
                layers.cloned().unwrap_or_default(),
                ChildOf(highway),
            ));
        };
        let mut chance = || {
            *serial = serial.wrapping_add(1);
            (*serial as f32 * 0.618_034).fract()
        };
        if hit {
            fire(FireLook::Flame, 0.30, 1.0, at, Vec3::ZERO);
            fire(FireLook::Flame, 0.22, 0.7, at + Vec3::new(chance() * 0.3 - 0.15, 0.0, 0.08), Vec3::ZERO);
            fire(FireLook::Glow, 0.26, 2.3, at, Vec3::ZERO);
        } else {
            fire(FireLook::Flame, 0.15, 0.5 + 0.3 * chance(), at + Vec3::X * (chance() * 0.3 - 0.15), Vec3::ZERO);
            fire(FireLook::Glow, 0.10, 1.6, at, Vec3::ZERO);
        }
        for _ in 0..if hit { 6 } else { 2 } {
            let angle = chance() * std::f32::consts::TAU;
            let velocity = Vec3::new(angle.sin() * 2.4, 3.2 + 3.0 * chance(), angle.cos() * 1.2);
            fire(FireLook::Spark, 0.3 + 0.25 * chance(), 0.10, at, velocity);
        }
    }
}

/// Fires grow, move and burn out. Each lane's light is as bright as the
/// youngest fire in it.
#[allow(clippy::type_complexity)]
fn burn(
    mut commands: Commands,
    (time, step): (Res<Time>, Res<HighwayStep>),
    highways: Query<(&Highway, &Kit)>,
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
        let glow = if track.run.star_active() { &kit.star.glow } else { &kit.lanes[fire.lane].glow };
        let left = 1.0 - t;
        let (shape, fade) = match fire.look {
            FireLook::Flame => {
                let grown = 1.0 - (1.0 - t).powi(3);
                transform.scale = Vec3::new(1.65 - 0.5 * t, 0.7 + 1.05 * grown, 1.0) * fire.size;
                transform.rotation = Quat::from_rotation_x(-0.25);
                (&kit.upright, kit.flame.at(left.sqrt()))
            }
            FireLook::Glow => {
                transform.scale = Vec3::splat(fire.size * (0.6 + 0.4 * t));
                let light = &mut bright.entry(parent.parent()).or_default()[fire.lane];
                *light = light.max(left);
                (&kit.plate, glow.at(left))
            }
            FireLook::Spark => {
                transform.scale = Vec3::splat(fire.size * left);
                transform.translation += fire.velocity * dt;
                fire.velocity.y -= 14.0 * dt;
                (&kit.upright, kit.flame.at(1.0))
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
