//! The cloud between the ground and the sky
//! (`docs/planning/engine/continuous-space-travel-spike.md`).
//!
//! A sky is a small chart of its country, so the land in the view is not the
//! same on the two sides of the way up. The land is hidden in cloud there, and
//! the view of the room goes to the view that the sky begins with, so that the
//! body keeps its size and its place on the screen.
//!
//! This reads the body that a view follows and asks its view. It decides
//! nothing.

use std::collections::HashMap;

use bevy::prelude::*;

use ambition_platformer2d_core::{BodyKinematics, SweepSample, Vec2 as AeVec2};
use ambition_platformer2d_shared_tangle::lifecycle::{LiveRoomInstance, LiveRooms};
use ambition_platformer2d_shared_tangle::markers::ControlledSubject;
use ambition_platformer2d_world::rooms::LiveRoomSpecs;
use ambition_render::rendering::view_haze::ViewHaze;
use ambition_sim_view::camera_snapshot::{ViewPullBack, ViewRequestSet};
use ambition_sim_view::presented_pose::PresentedPose;
use ambition_sim_view::{LocalView, ResolvedViewSubject};

use super::sky::cloud_of;
use crate::sky::{smoothstep, Planet, COUNTRY, GROUND_Y};

/// Where the climb ends: a body that comes down out of a sky is this far under
/// the edge of the room, past its own half height (px).
const ARRIVES: f32 = 32.0 + 60.0;
/// The parts of the climb in which the cloud comes, the view goes back, and
/// the view lets go of the room. The room is let go only in full cloud: past
/// its edges there is nothing to see.
const CLOUD: [f32; 2] = [0.15, 0.60];
const ZOOM: [f32; 2] = [0.0, 0.60];
const RELEASE: [f32; 2] = [0.60, 0.75];
/// The heights in a sky between which the cloud goes. A body arrives at 1000.
const CLEAR: [f32; 2] = [1150.0, 1400.0];
/// How fast the climb comes and goes when a body begins or ends its flight (Hz).
const GATE_HZ: f32 = 6.0;

/// What a place on the way up asks of a view.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Climb {
    cloud: f32,
    /// `None`: the room has its own views.
    view: Option<ViewPullBack>,
}

/// The climb of a body that flies in a room under a sky: its middle at `y`, in
/// a room `height` high. `flies` is 1 for a body that flies.
fn room_climb(y: f32, half: f32, height: f32, flies: f32) -> Climb {
    let reach = crate::sky::approach_depth(height);
    let p = (1.0 - ((y - half - ARRIVES) / reach).clamp(0.0, 1.0)) * flies;
    Climb {
        cloud: smoothstep(CLOUD, p),
        view: Some(ViewPullBack {
            zoom: 1.0 + (COUNTRY.zoom - 1.0) * smoothstep(ZOOM, p),
            lean: AeVec2::new(0.0, COUNTRY.lean),
            release: smoothstep(RELEASE, p),
        }),
    }
}

/// The climb `height` over the ground, in a sky. The sky has its own views.
fn sky_climb(height: f32) -> Climb {
    Climb { cloud: 1.0 - smoothstep(CLEAR, height), view: None }
}

/// What a view keeps of its climb.
#[derive(Clone, Copy)]
struct Kept {
    room: LiveRoomInstance,
    in_a_sky: bool,
    at: AeVec2,
    drift: AeVec2,
    gate: f32,
}

#[allow(clippy::too_many_arguments)]
fn climb(
    mut commands: Commands,
    time: Res<Time>,
    rooms: LiveRoomSpecs,
    live: LiveRooms,
    stages: ambition_platformer2d_shared_tangle::lifecycle::LiveRoomOf<ambition_platformer2d_world::rooms::RoomSetPieces>,
    controlled: Res<ControlledSubject>,
    (fliers, rides): (ambition_mount::Fliers, ambition_mount::ActiveRides),
    bodies: Query<(&BodyKinematics, Option<&PresentedPose>, Option<&SweepSample>)>,
    mut views: Query<(Entity, &ResolvedViewSubject, Option<&mut ViewPullBack>, Option<&mut ViewHaze>), With<LocalView>>,
    mut kept: Local<HashMap<Entity, Kept>>,
) {
    kept.retain(|view, _| views.contains(*view));
    let dt = time.delta_secs();
    for (view, subject, pull, haze) in &mut views {
        let asked = subject.0.or(controlled.0).and_then(|body| {
            let (kinematics, pose, step) = bodies.get(body).ok()?;
            let room = live.of(body)?;
            let spec = rooms.rooms().spec(rooms.definition_in(room)?);
            if let Some(stage) = stages.in_room(room) {
                let t = stage.sky.progress();
                if t < 1. {
                    let amount = smoothstep([0., 0.45], t.min(1. - t));
                    let climb = Climb { cloud: amount, view: None };
                    return Some((climb, ViewHaze {
                        colour: LinearRgba::rgb(0.78, 0.88, 0.96),
                        amount,
                        over_actors: true,
                        drift: Vec2::new(-420. * t, 760. * t),
                    }));
                }
            }
            let sky = Planet::with_sky(&spec.id);
            let planet = sky.or_else(|| Planet::over(spec))?;
            let at = kinematics.pos + pose.map_or(AeVec2::ZERO, |pose| pose.delta());
            let flies = if fliers.flies(body) { 1.0 } else { 0.0 };
            let before = kept.get(&view).copied();
            let mut now = match before {
                Some(before) if before.room == room => Kept {
                    drift: before.drift - (at - before.at),
                    gate: before.gate + (flies - before.gate) * (1.0 - (-GATE_HZ * dt).exp()),
                    ..before
                },
                // Another chart: the cloud goes by at the body's own speed. A
                // body that falls out of a sky comes out of its cloud too.
                before => {
                    let step = step.map_or(AeVec2::ZERO, |step| step.curr - step.prev);
                    let speed = if kinematics.vel != AeVec2::ZERO { kinematics.vel * dt } else { step };
                    Kept {
                        room,
                        in_a_sky: sky.is_some(),
                        at,
                        drift: before.map_or(AeVec2::ZERO, |before| before.drift - speed),
                        gate: if before.is_some_and(|before| before.in_a_sky) { 1.0 } else { flies },
                    }
                }
            };
            now.at = at;
            kept.insert(view, now);
            let climb = match sky {
                Some(_) => sky_climb(GROUND_Y - at.y),
                None => {
                    let width = rides.mount_of(body).and_then(|ship| bodies.get(ship).ok())
                        .map_or(kinematics.size().x, |(ship, ..)| ship.size().x);
                    let height = if now.gate > 0.0 { crate::sky::clearance(&spec.world, at.x, width) } else { spec.world.size.y };
                    room_climb(at.y, kinematics.size().y * 0.5, height, now.gate)
                }
            };
            Some((climb, ViewHaze { colour: cloud_of(planet), amount: climb.cloud, over_actors: rides.mount_of(body).is_none(), drift: Vec2::new(now.drift.x, now.drift.y) }))
        });
        let (next_pull, next_haze) = match asked {
            Some((climb, haze)) => (climb.view.filter(|pull| pull.zoom > 1.0), Some(haze).filter(|haze| haze.amount > 0.0)),
            None => {
                kept.remove(&view);
                (None, None)
            }
        };
        // A write only: this frame's camera reads the components.
        match (pull, next_pull) {
            (Some(mut pull), next) => {
                pull.set_if_neq(next.unwrap_or_default());
            }
            (None, Some(next)) => {
                commands.entity(view).insert(next);
            }
            (None, None) => {}
        }
        match (haze, next_haze) {
            (Some(mut haze), next) => {
                haze.set_if_neq(next.unwrap_or_default());
            }
            (None, Some(next)) => {
                commands.entity(view).insert(next);
            }
            (None, None) => {}
        }
    }
}

/// Each body exhales at a different time. A paused clock emits no more breath.
fn breath(
    mut vfx: ambition_vfx::vfx::VfxWriter,
    mut last: Local<u64>,
    rooms: Query<(&LiveRoomInstance, &ambition_platformer2d_world::rooms::RoomSetPieces)>,
    live: LiveRooms,
    bodies: Query<(Entity, &BodyKinematics), With<ambition_characters::actor::CharacterForm>>,
) {
    use ambition_vfx::vfx::{ParticleKind, VfxMessage};
    let tick = vfx.tick();
    let elapsed = tick.saturating_sub(*last).min(6);
    *last = tick;
    if elapsed == 0 {
        return;
    }
    for (room, pieces) in &rooms {
        if pieces.sky.theme.as_deref() != Some("pirate_upper_air") || pieces.sky.progress() < 0.5 {
            continue;
        }
        for (body, kin) in &bodies {
            let phase = (tick + (body.to_bits() % 144) * 47) % 144;
            if phase >= elapsed || live.of(body) != Some(*room) {
                continue;
            }
            let side = if kin.facing < 0. { -1. } else { 1. };
            let size = kin.size();
            let mouth = kin.pos + AeVec2::new(side * size.x * 0.38, -size.y * 0.28);
            vfx.write_in(Some(*room), VfxMessage::Jet {
                pos: mouth, toward: AeVec2::new(side, -0.45),
                spread: 0.28, speed: 54., count: 4,
                color: [0.85, 0.94, 1., 0.54], kind: ParticleKind::Smoke,
            });
        }
    }
}

/// Move the view with the swell. Keep the deck and each body on it in one frame.
fn sea_swell(
    time: Res<Time>,
    rooms: LiveRoomSpecs,
    stages: ambition_platformer2d_shared_tangle::lifecycle::LiveRoomOf<ambition_platformer2d_world::rooms::RoomSetPieces>,
    views: Query<Entity, With<LocalView>>,
    mut frames: ResMut<ambition_render::rendering::PresentedViewFrames>,
    mut vfx: ambition_vfx::vfx::VfxWriter,
    mut last: Local<u64>,
) {
    use ambition_vfx::vfx::{ParticleKind, VfxMessage};
    let tick = vfx.tick();
    let spray = tick / 9 != *last;
    *last = tick / 9;
    let phase = time.elapsed_secs_wrapped() * std::f32::consts::TAU / 3.2;
    for (room, definition) in rooms.live_rooms() {
        if definition.id() != "pvn_voyage_ship" { continue; }
        let sea = stages.in_room(room).map_or(1., |stage| match stage.sky.theme.as_deref() {
            None | Some("pirate_island_passage") => 1.,
            _ => 1. - stage.sky.progress(),
        });
        if sea <= 0. { continue; }
        for view in &views {
            if let Some(frame) = frames.of_mut(view).filter(|frame| frame.room == room) {
                frame.plane_center.y += 3. * phase.sin() * sea;
            }
        }
        if spray && phase.cos() > 0. {
            vfx.write_in(Some(room), VfxMessage::Jet {
                pos: AeVec2::new(2264., 896.), toward: AeVec2::new(-0.45, -1.),
                spread: 0.55, speed: 265., count: 7,
                color: [0.76, 0.95, 1., 0.8 * sea], kind: ParticleKind::Dust,
            });
        }
    }
}

pub fn install(app: &mut App) {
    use ambition_render::rendering::{apply_view_frames_to_2d_cameras, present_view_frames, PresentedViewFrames, ViewCameraSet};
    app.add_systems(Update, sea_swell.in_set(ViewCameraSet)
        .after(present_view_frames).before(apply_view_frames_to_2d_cameras)
        .run_if(resource_exists::<PresentedViewFrames>)
        .run_if(ambition_platformer2d_shared_tangle::lifecycle::session_world_exists)
        .run_if(super::in_a_room(|room| room.id == "pvn_voyage_ship")));
    app.add_systems(
        Update,
        (climb.in_set(ViewRequestSet), breath).run_if(ambition_platformer2d_shared_tangle::lifecycle::session_world_exists),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    /// On the two sides of the way up a view asks for one picture, and past
    /// the edge of a room there is only cloud.
    #[test]
    fn the_room_and_the_sky_agree_where_they_meet() {
        for height in [640.0, 768.0, 1536.0, 3000.0] {
            let half = 24.0;
            let up = room_climb(half + ARRIVES, half, height, 1.0);
            let view = up.view.unwrap();
            assert_eq!((up.cloud, view.zoom, view.lean.y, view.release), (1.0, COUNTRY.zoom, COUNTRY.lean, 1.0));
            assert_eq!(sky_climb(crate::sky::BOTTOM + half + ARRIVES).cloud, 1.0);
            for step in 0..200 {
                let here = room_climb(height * step as f32 / 200.0, half, height, 1.0);
                assert!(here.view.unwrap().release == 0.0 || here.cloud == 1.0, "the room is let go in the clear: {here:?}");
                // One who stands on a high place is in no cloud.
                let stands = room_climb(height * step as f32 / 200.0, half, height, 0.0);
                assert_eq!((stands.cloud, stands.view.unwrap().zoom, stands.view.unwrap().release), (0.0, 1.0, 0.0));
            }
        }
        assert_eq!(sky_climb(CLEAR[1]).cloud, 0.0);
    }
}
