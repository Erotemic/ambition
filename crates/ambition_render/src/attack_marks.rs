//! Draw the attack marks modules submit, as light in their rooms.
//!
//! A mark has no outline and no meter: it is a part of the scene, not a
//! reading of a hitbox. Light gathers where the blow lands, flat across what
//! it hits and soft at the ends; what moves in it closes, and is closed when
//! the blow lands.

use std::collections::BTreeMap;

use ambition_platformer2d_core::config::{WORLD_Z_BLOCK, WORLD_Z_FX, WORLD_Z_PLAYER};
use ambition_platformer2d_shared_tangle::body::geometry::PartSource;
use ambition_platformer2d_shared_tangle::lifecycle::{
    ActiveSessionScope, LiveRoomInstance, LiveRooms, SessionSpawnScope, SpawnSessionScopedExt,
};
use ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase;
use ambition_sim_view::{BossFrameIndex, HazardLaneFact};
use ambition_vfx::vfx::{AttackMark, AttackMarkKey, AttackMarks, MarkShape};
use bevy::prelude::*;

use crate::folded_mesh::{Composite, FoldedMesh, FoldedMeshSync, Tris};

pub(crate) struct AttackMarksPlugin;

impl Plugin for AttackMarksPlugin {
    fn build(&self, app: &mut App) {
        if app.get_sub_app(bevy::render::RenderApp).is_some() {
            app.add_systems(
                Update,
                (show_marks, show_hazard_lanes)
                    .after(Platformer2dSimulationPhase::CoreSimulation)
                    .before(FoldedMeshSync),
            );
        }
    }
}

#[derive(Component)]
struct LiveMark {
    key: AttackMarkKey,
    room: LiveRoomInstance,
}

/// The light of a boss's hazard column, by the boss's view id.
#[derive(Component)]
struct LaneLight {
    boss: String,
    room: LiveRoomInstance,
}

/// What a light looks like, wherever it was asked for.
struct Light {
    center: Vec2,
    half: Vec2,
    progress: f32,
    active: bool,
    shape: MarkShape,
    angle: f32,
    color: [f32; 4],
}

impl From<&AttackMark> for Light {
    fn from(mark: &AttackMark) -> Self {
        Self {
            center: mark.center,
            half: mark.half,
            progress: mark.progress,
            active: mark.active,
            shape: mark.shape,
            angle: mark.angle,
            color: mark.color,
        }
    }
}

/// A column of light that stands where the hazard will: faint and drawing in
/// while it warns, and full while it hurts. It is a band and not a pool,
/// because the volume goes on below the floor of its room.
fn lane_light(lane: &HazardLaneFact) -> Light {
    let half = lane.size * 0.5;
    Light {
        center: lane.center,
        half: Vec2::new(half.y, half.x),
        progress: if lane.striking { 0.0 } else { lane.progress },
        active: lane.striking,
        shape: MarkShape::Band,
        // The band fades at its far end: that end is the top.
        angle: -std::f32::consts::FRAC_PI_2,
        // Cold, then hot: a gold warning is lost on brass (light only adds),
        // and the turn to red says that it hurts now.
        color: if lane.striking { [1.0, 0.2, 0.05, 1.4] } else { [0.15, 0.65, 1.0, 1.3] },
    }
}

fn show_hazard_lanes(
    mut commands: Commands,
    frames: Option<Res<BossFrameIndex>>,
    session: Option<Res<ActiveSessionScope>>,
    mut visible: Query<(Entity, &LaneLight, &mut FoldedMesh)>,
) {
    let Some(frames) = frames else { return };
    let mut pending: BTreeMap<_, _> = frames
        .iter()
        .filter_map(|(id, frame)| Some(((frame.room?, id), frame.hazard_lane?)))
        .collect();
    for (entity, drawn, mut mesh) in &mut visible {
        match pending.remove(&(drawn.room, drawn.boss.as_str())) {
            Some(lane) => *mesh = light_mesh(&lane_light(&lane), None),
            None => commands.entity(entity).despawn(),
        }
    }
    if let Some(scope) = SessionSpawnScope::for_optional_active_session(session.as_deref()) {
        for ((room, boss), lane) in pending {
            commands.spawn_session_scoped(
                scope.in_room(Some(room)),
                (
                    Name::new("Hazard lane light"),
                    Transform::default(),
                    Visibility::default(),
                    LaneLight { boss: boss.to_owned(), room },
                    light_mesh(&lane_light(&lane), None),
                ),
            );
        }
    }
}

fn show_marks(
    mut commands: Commands,
    marks: Option<Res<AttackMarks>>,
    session: Option<Res<ActiveSessionScope>>,
    rooms: LiveRooms,
    mut visible: Query<(Entity, &LiveMark, &mut FoldedMesh)>,
) {
    let Some(marks) = marks.filter(|marks| marks.is_changed()) else {
        return;
    };
    let mut pending: BTreeMap<_, _> = marks
        .0
        .iter()
        .filter(|mark| rooms.of(mark.key.owner) == Some(mark.room))
        .map(|mark| (&mark.key, mark))
        .collect();
    for (entity, mark, mut mesh) in &mut visible {
        if let Some(next) = pending.get(&mark.key) {
            if mark.room == next.room {
                *mesh = light_mesh(&(*next).into(), Some(next.key.owner));
                pending.remove(&mark.key);
                continue;
            }
        }
        commands.entity(entity).despawn();
    }
    if let Some(scope) = SessionSpawnScope::for_optional_active_session(session.as_deref()) {
        for (key, mark) in pending {
            let mesh = light_mesh(&mark.into(), Some(mark.key.owner));
            commands.spawn_session_scoped(
                scope.in_room(Some(mark.room)),
                (
                    Name::new("Attack mark"),
                    Transform::default(),
                    Visibility::default(),
                    LiveMark {
                        key: key.clone(),
                        room: mark.room,
                    },
                    mesh,
                ),
            );
        }
    }
}

/// Light over a grid: its alpha at each point is the product of the profile
/// `across` (x, alpha) and the profile `along` (y, alpha), each in the mark's
/// own frame, which `place` puts in the world.
fn sheet(tris: &mut Tris, across: &[(f32, f32)], along: &[(f32, f32)], rgb: [f32; 3], alpha: f32, place: impl Fn(Vec2) -> Vec2) {
    let first = tris.positions.len() as u32;
    let wide = across.len() as u32;
    for &(y, down) in along {
        for &(x, side) in across {
            tris.vertex(place(Vec2::new(x, y)), [rgb[0], rgb[1], rgb[2], side * down * alpha]);
        }
    }
    for row in 0..along.len() as u32 - 1 {
        for col in 0..wide - 1 {
            let at = first + row * wide + col;
            tris.indices.extend_from_slice(&[at, at + 1, at + wide + 1, at, at + wide + 1, at + wide]);
        }
    }
}

/// Full between the ends and out at them: how a mark's light goes across it.
fn flat(half: f32, soft: f32) -> [(f32, f32); 6] {
    let inner = (half - soft).max(half * 0.35);
    let mid = (inner + half) * 0.5;
    [(-half, 0.0), (-mid, 0.42), (-inner, 1.0), (inner, 1.0), (mid, 0.42), (half, 0.0)]
}

/// A light of its own: out at its edges, brightest at `x`.
fn peak(x: f32, half: f32) -> [(f32, f32); 5] {
    [(x - half, 0.0), (x - half * 0.4, 0.4), (x, 1.0), (x + half * 0.4, 0.4), (x + half, 0.0)]
}

fn white(rgb: [f32; 3], by: f32) -> [f32; 3] {
    rgb.map(|c| c + (1.0 - c) * by)
}

fn light_mesh(mark: &Light, owner: Option<Entity>) -> FoldedMesh {
    let mut tris = Tris::default();
    let turn = Vec2::from_angle(mark.angle);
    let place = |p: Vec2| mark.center + turn.rotate(p);
    // A live blow is drawn by its own effects; its mark goes out under them.
    let (p, power) = if mark.active {
        (1.0, 0.7 * (1.0 - mark.progress).powi(2))
    } else {
        // It is seen at once, and is brightest as the blow comes.
        (mark.progress, 0.5 + 0.5 * mark.progress)
    };
    let [r, g, b, strength] = mark.color;
    let (power, rgb) = (power * strength, [r, g, b]);
    match mark.shape {
        MarkShape::Ground => ground(&mut tris, mark, rgb, p, power, place),
        MarkShape::Band => band(&mut tris, mark, rgb, p, power, place),
        MarkShape::Round => round(&mut tris, mark, rgb, p, power),
    }
    FoldedMesh {
        tris,
        root: mark.center,
        source: PartSource::World { owner },
        // Scenery and actors can cover a warning if it uses the terrain depth.
        // A halo is round a body in the air: the floor covers the part under it.
        z: match (mark.active, mark.shape) {
            (_, MarkShape::Round) => WORLD_Z_BLOCK - 0.5,
            (true, _) => WORLD_Z_FX - 1.0,
            (false, _) => WORLD_Z_PLAYER + 1.0,
        },
        composite: Composite::Add,
    }
}

/// Light that wells up from the lower edge: a pool on the floor, tongues that
/// climb out of it, and two glints that run in from the ends and meet when the
/// blow lands. Over a tall box (a bolt's column) a thin shaft stands, which
/// draws in to a line as the bolt comes: the pool under it states its width.
fn ground(tris: &mut Tris, mark: &Light, rgb: [f32; 3], p: f32, power: f32, place: impl Fn(Vec2) -> Vec2 + Copy) {
    let Vec2 { x: w, y: h } = mark.half;
    let floor = h;
    let across = flat(w, 22.0);
    let tall = h > 2.0 * w;
    if tall {
        let shaft = peak(0.0, w * (1.0 - 0.72 * p));
        sheet(tris, &shaft, &[(-h, 0.12), (0.0, 0.4), (floor, 1.0)], white(rgb, 0.15), 0.42 * power, place);
    } else {
        sheet(tris, &across, &[(-h, 0.0), (-h * 0.2, 0.25), (floor, 1.0)], rgb, 0.26 * power, place);
    }
    // The pool is thin, so it reads as the floor and not as a wall.
    let deep = (h * 0.7).clamp(5.0, 16.0);
    sheet(tris, &across, &[(floor - deep, 0.0), (floor - deep * 0.35, 0.4), (floor, 1.0)], white(rgb, 0.25), 0.75 * power, place);
    if mark.active {
        return;
    }
    let count = ((2.0 * w / 17.0) as usize).clamp(3, 48);
    for k in 0..count {
        let vary = |n: f32| ((k as f32 * 12.9898 + n * 78.233).sin() * 43758.547).fract().abs();
        let x = -w + 2.0 * w * (k as f32 + 0.2 + 0.6 * vary(1.0)) / count as f32;
        let wave = 0.72 + 0.28 * (p * (16.0 + 9.0 * vary(2.0)) + 6.3 * vary(3.0)).sin();
        let high = (2.0 * h).min(90.0) * (0.25 + 0.75 * p) * (0.35 + 0.65 * vary(4.0)) * wave;
        let thick = 4.0 + 3.5 * vary(5.0);
        sheet(tris, &peak(x, thick), &[(floor - high, 0.0), (floor - high * 0.45, 0.45), (floor, 1.0)], white(rgb, 0.1), 0.42 * power, place);
    }
    for side in [-1.0, 1.0] {
        let x = side * (w - 6.0).max(0.0) * (1.0 - p);
        sheet(tris, &peak(x, (w * 0.35).min(26.0)), &[(floor - 5.0, 0.0), (floor - 1.5, 1.0), (floor, 0.8)], white(rgb, 0.75), power, place);
    }
}

/// A streak along the box: soft at both sides, with light that runs down it.
fn band(tris: &mut Tris, mark: &Light, rgb: [f32; 3], p: f32, power: f32, place: impl Fn(Vec2) -> Vec2 + Copy) {
    let Vec2 { x: w, y: h } = mark.half;
    let across = [(-h, 0.0), (-h * 0.55, 0.55), (0.0, 1.0), (h * 0.55, 0.55), (h, 0.0)];
    let along = [(-w, 0.7), (0.0, 1.0), (w * 0.7, 0.8), (w, 0.0)];
    sheet(tris, &along, &across, rgb, 0.34 * power, place);
    // The streak draws in to its middle as the blow comes.
    let thin = |y: f32| y * (0.75 - 0.6 * p);
    sheet(tris, &along, &across.map(|(y, a)| (thin(y), a)), white(rgb, 0.45), 0.5 * power, place);
    if !mark.active {
        for k in 0..3 {
            let x = -w + 2.0 * w * (p * 2.0 + k as f32 / 3.0).fract();
            let run = [(x - 60.0, 0.0), (x, 1.0), (x + 12.0, 0.0)].map(|(x, a)| (x.clamp(-w, w), a));
            sheet(tris, &run, &across.map(|(y, a)| (y * 0.3, a)), white(rgb, 0.7), 0.7 * power, place);
        }
    }
}

/// A halo as wide as the box, and a second one that closes on it from inside.
fn round(tris: &mut Tris, mark: &Light, rgb: [f32; 3], p: f32, power: f32) {
    const STEPS: usize = 56;
    let turn: [(f32, f32); STEPS + 1] = std::array::from_fn(|k| (std::f32::consts::TAU * k as f32 / STEPS as f32, 1.0));
    let polar = |at: Vec2| mark.center + Vec2::from_angle(at.x) * mark.half * at.y;
    sheet(tris, &turn, &[(0.72, 0.0), (0.92, 0.3), (0.985, 1.0), (1.0, 0.0)], rgb, 0.3 * power, polar);
    if !mark.active && p < 1.0 {
        let r = 0.2 + 0.77 * p;
        sheet(tris, &turn, &[(r - 0.1, 0.0), (r, 1.0), (r + 0.03, 0.0)], white(rgb, 0.4), 0.5 * power, polar);
    }
}
