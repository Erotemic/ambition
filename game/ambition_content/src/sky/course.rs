//! A pilot can select a planet and hold the course control to steer there.
//! The ship still uses its normal controls, speed limits and collisions.

use ambition_characters::action_scheme::{ResolvedTechniqueEdges, declare_native_technique_route};
use ambition_characters::control::ActorControl;
use ambition_combat::extension::status::BodyStatuses;
use ambition_entity_catalog::action_scheme::{ActionGate, ActionId, ActionSpec, ControlSlot};
use ambition_mount::{ActiveRides, EnclosesRider, MountsSteeredByRiders};
use ambition_platformer2d::actors::control::AcceptedControlReaders;
use ambition_platformer2d_core::{BodyKinematics, LocalAxes};
use ambition_platformer2d_shared_tangle::frame_env::ResolvedMotionFrame;
use ambition_platformer2d_shared_tangle::lifecycle::{InRoomInstance, LiveRoomInstance};
use ambition_platformer2d_world::rooms::LiveRoomDefinition;
use bevy::prelude::*;

use super::{GROUND_Y, Planet, TOP, nearest_turn, planets_in, round_factor, space_at};
use ambition_platformer2d::world::rooms::RoomSpec;

pub(crate) const NEXT: &str = "ship_next_planet";
pub(crate) const FOLLOW: &str = "ship_follow_course";
const PREFIX: &str = "imagination_ship.course.";

pub(super) fn controls() -> [ActionSpec; 2] {
    [
        (NEXT, ControlSlot::Projectile, "Next planet"),
        (FOLLOW, ControlSlot::Attack, "Follow course"),
    ]
    .map(|(id, slot, name)| ActionSpec {
        id: ActionId::new(id),
        slot,
        display_name: Some(name.into()),
        visual: None,
        gate: ActionGate::Technique(id.into()),
    })
}

pub(crate) fn home(room: &RoomSpec) -> Option<&'static Planet> {
    Planet::with_sky(&room.id).or_else(|| Planet::over(room))
}

pub(crate) fn space(room: &RoomSpec) -> Option<&str> {
    home(room)
        .map(|planet| planet.space)
        .or_else(|| space_at(&room.id).map(|_| room.id.as_str()))
}

fn selected(status: Option<&BodyStatuses>) -> Option<&str> {
    status?.0.iter().find_map(|key| key.strip_prefix(PREFIX))
}

pub(crate) fn destination(
    room: &RoomSpec,
    status: Option<&BodyStatuses>,
) -> Option<&'static Planet> {
    let planets = planets_in(space(room)?);
    let selected = selected(status);
    let here = home(room).map(|p| p.sky);
    planets
        .clone()
        .find(|p| Some(p.sky) == selected)
        .or_else(|| planets.clone().find(|p| Some(p.sky) != here))
        .or_else(|| planets.into_iter().next())
}

/// The course in the axes of the room. The display and the pilot use the same direction.
pub(crate) fn direction(room: &RoomSpec, at: Vec2, target: &Planet) -> Vec2 {
    if let Some(surface) = Planet::over(room) {
        if surface.sky != target.sky {
            return Vec2::NEG_Y;
        }
        if at.y
            < super::approach_depth(super::clearance(
                &room.world,
                at.x,
                crate::imagination_ship::HALF[0] * 2.0,
            )) + 60.0
        {
            return Vec2::Y;
        }
        return Vec2::ZERO;
    }
    heading(&room.id, at, target)
}

/// Turn above the cloud until the climb points at the destination.
/// The nearest copy of a longitude can be on either side of the chart seam.
fn heading(room: &str, at: Vec2, target: &Planet) -> Vec2 {
    if let Some(home) = Planet::with_sky(room) {
        if home.sky == target.sky {
            return Vec2::Y;
        }
        let launch = home.to_sky(target.at()).x;
        let dx = launch + nearest_turn(home.ring, launch, at.x) - at.x;
        let height = GROUND_Y - at.y;
        let side = dx * round_factor(home, height);
        let climb = if dx.abs() < home.ring * 0.025 {
            -1.0
        } else {
            (height - TOP * 0.57) / 400.0
        };
        return Vec2::new(side / 400.0, climb.clamp(-1.0, 1.0)).clamp_length_max(1.0);
    }
    let mut way = (target.at() - at).normalize_or_zero();
    // A flight can start behind another planet. Turn past its sky first.
    for other in planets_in(room).filter(|p| p.sky != target.sky) {
        let away = at - other.at();
        if away.length() < other.pull() && away.dot(way) < 0.0 {
            let tangent = away.normalize_or_zero().perp();
            way = if tangent.dot(way) < 0.0 {
                -tangent
            } else {
                tangent
            };
            break;
        }
    }
    way
}

fn follow_ship_course(
    rides: ActiveRides,
    rooms: Query<(&LiveRoomInstance, &LiveRoomDefinition)>,
    mut pilots: Query<(&ResolvedTechniqueEdges, &mut ActorControl)>,
    mut ships: Query<(
        &EnclosesRider,
        &InRoomInstance,
        &BodyKinematics,
        &ResolvedMotionFrame,
        Option<&mut BodyStatuses>,
    )>,
    mut commands: Commands,
) {
    for (pilot, ship) in rides.pairs() {
        let Ok((edges, mut control)) = pilots.get_mut(pilot) else {
            continue;
        };
        let follow = edges.edge(FOLLOW);
        let next = edges.pressed(NEXT);
        let Ok((cabin, stamp, body, frame, status)) = ships.get_mut(ship) else {
            continue;
        };
        // Keep the first destination even if the pilot climbs by hand.
        if !cabin
            .controls
            .0
            .iter()
            .any(|action| action.id.as_str() == FOLLOW)
        {
            continue;
        }
        if !next && !follow.held && !follow.pressed && selected(status.as_deref()).is_some() {
            continue;
        }
        let Some((_, room)) = rooms.iter().find(|(id, _)| **id == stamp.0) else {
            continue;
        };
        let guided = (follow.held || follow.pressed) && control.0.locomotion.vec().length() < 0.2;
        let Some(mut target) = destination(room.spec(), status.as_deref()) else {
            continue;
        };
        if next {
            let mut planets = planets_in(target.space).cycle();
            planets.find(|p| p.sky == target.sky);
            target = planets.next().unwrap();
        }
        // Keep the course on the ship across room changes and rewinds.
        if selected(status.as_deref()) != Some(target.sky) {
            let key = format!("{PREFIX}{}", target.sky);
            if let Some(mut status) = status {
                status.0.retain(|key| !key.starts_with(PREFIX));
                status.0.push(key);
            } else {
                commands.entity(ship).insert(BodyStatuses(vec![key]));
            }
        }
        if guided {
            let way = direction(room.spec(), body.pos, target);
            let down = frame.down();
            let stick = Vec2::new(way.dot(Vec2::new(down.y, -down.x)), way.dot(down));
            control.0.locomotion = LocalAxes::new(stick.x, stick.y);
        }
    }
}

pub(super) fn install(app: &mut App) {
    use ambition_platformer2d_shared_tangle::schedule::SimScheduleExt;
    for id in [NEXT, FOLLOW] {
        declare_native_technique_route(app, id, "ambition_content::sky::course", "follow_ship_course");
    }
    let sim = app.sim_schedule();
    app.add_systems(
        sim,
        follow_ship_course
            .in_set(AcceptedControlReaders)
            .before(MountsSteeredByRiders),
    );
}
