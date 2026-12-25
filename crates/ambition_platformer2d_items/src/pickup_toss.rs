//! Advance a new pickup until a body can collect it.

use ambition_combat::components::CenteredAabb;
use ambition_platformer2d_core::movement::sweep_ball;
use ambition_platformer2d_shared_tangle::gravity::GravityCtx;
use ambition_platformer2d_shared_tangle::lifecycle::{InRoomInstance, RoomFreeze};
use ambition_platformer2d_world::collision::{CollisionWorld, ComposedRooms};
use ambition_time::WorldTime;
use bevy::prelude::*;

use crate::pickups::PickupCollectLock;

#[derive(Clone, Component)]
#[require(PickupCollectLock)]
pub struct PickupToss {
    remaining: f32,
    velocity: Option<Vec2>,
    side: f32,
}

impl PickupToss {
    pub(crate) fn new(sequence: u64) -> Self {
        Self {
            remaining: 0.34,
            velocity: None,
            side: if sequence % 2 == 0 { 1.0 } else { -1.0 },
        }
    }

    pub(crate) fn probe(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut hasher = ambition_platformer2d_core::snapshot::PortableHasher::new();
        self.remaining.to_bits().hash(&mut hasher);
        self.velocity.map(|velocity| [velocity.x.to_bits(), velocity.y.to_bits()]).hash(&mut hasher);
        self.side.to_bits().hash(&mut hasher);
        hasher.finish()
    }
}

pub fn advance_pickup_tosses(
    mut commands: Commands,
    clock: Res<WorldTime>,
    freeze: RoomFreeze,
    gravity: GravityCtx,
    collision: CollisionWorld,
    mut pickups: Query<(Entity, &mut CenteredAabb, &mut PickupToss, Option<&InRoomInstance>)>,
) {
    let mut composed = ComposedRooms::default();
    for (entity, mut bounds, mut toss, room) in &mut pickups {
        let dt = clock.sim_dt() * freeze.scale_of(entity);
        if dt <= 0.0 {
            continue;
        }
        let down = gravity.dir_at(room.map(|room| room.0), bounds.center);
        let right = Vec2::new(down.y, -down.x);
        let mut velocity = toss.velocity.unwrap_or(right * (toss.side * 48.0) - down * 106.0);
        velocity += down * (1450.0 * dt);
        let delta = velocity * dt;
        let hit = composed.solids(&collision, room)
            .and_then(|world| sweep_ball(world, bounds.center, 5.0, delta, down));
        if let Some(hit) = hit {
            bounds.center += delta * hit.toi + hit.normal * 0.05;
            let inward = velocity.dot(hit.normal);
            if inward < 0.0 {
                velocity -= hit.normal * (1.2 * inward);
            }
        } else {
            bounds.center += delta;
        }
        toss.remaining -= dt;
        toss.velocity = Some(velocity);
        if toss.remaining <= 0.0 {
            commands.entity(entity).remove::<(PickupToss, PickupCollectLock)>();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambition_platformer2d_core::{RoomGeometry, SurfaceChain, World as Room};
    use ambition_platformer2d_shared_tangle::gravity::BaseGravity;
    use ambition_platformer2d_shared_tangle::lifecycle::{LiveRoomInstance, RoomInstanceRoot};

    #[test]
    fn a_pickup_launches_against_gravity_and_lands_on_its_rooms_slope() {
        let mut app = App::new();
        let a = LiveRoomInstance::ACTIVATION;
        let b = a.next();
        let mut gravity = BaseGravity::in_room(Some(a), Vec2::X);
        gravity.turn(Some(b), Vec2::X);
        app.insert_resource(gravity);
        app.insert_resource(WorldTime::new(1.0 / 60.0, 1.0 / 60.0));
        app.add_systems(Update, advance_pickup_tosses);
        let slope = SurfaceChain::open("slope", vec![Vec2::new(155.0, 168.0), Vec2::new(153.0, 88.0)]);
        let launch = Vec2::new(121.0, 126.0);
        let [above_slope, no_slope] = [a, b].map(|room| {
            let mut geometry = Room::new("launch", Vec2::splat(320.0), Vec2::ZERO, Vec::new());
            if room == a {
                geometry.chains = vec![slope.clone()].into();
            }
            app.world_mut().spawn((room, RoomInstanceRoot, RoomGeometry(geometry)));
            app.world_mut().spawn((
                InRoomInstance(room),
                CenteredAabb::from_center_size(launch, Vec2::splat(12.0)),
                PickupToss::new(0),
            )).id()
        });

        let pos = |app: &App, entity| app.world().get::<CenteredAabb>(entity).unwrap().center;
        for _ in 0..5 {
            app.update();
        }
        assert!(pos(&app, above_slope).x < launch.x);
        assert_eq!(pos(&app, above_slope), pos(&app, no_slope));
        assert!(app.world().get::<PickupCollectLock>(above_slope).is_some());
        for _ in 0..20 {
            app.update();
        }
        assert!(pos(&app, above_slope).x > launch.x);
        assert!(pos(&app, above_slope).x < 149.0);
        assert!(pos(&app, no_slope).x > 154.0);
        assert!(app.world().get::<PickupCollectLock>(above_slope).is_none());
        assert!(app.world().get::<PickupToss>(above_slope).is_none());
    }
}
