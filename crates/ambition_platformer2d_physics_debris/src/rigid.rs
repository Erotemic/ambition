//! Move admitted debris with bounded Avian contacts in eligible rooms.

use ambition_persistence::settings::{ResolvedVisualQuality, VisualQualityProfile};
use ambition_platformer2d_core::{self as ae, AabbExt, config::{bevy_size_to_world, world_to_bevy}};
use ambition_platformer2d_shared_tangle::gravity::GravityCtx;
use ambition_platformer2d_shared_tangle::lifecycle::{
    InRoomInstance, RoomFreeze, RoomVisual, SessionScopedEntity,
    SessionSpawnScope, SpawnSessionScopedExt,
};
use ambition_platformer2d_shared_tangle::physics::PhysicsSandboxSettings;
use ambition_platformer2d_world::collision::{CollisionWorld, GeometryRevision};
use ambition_time::ClockState;
use avian2d::prelude::*;
use bevy::{ecs::system::SystemParam, prelude::*};

use super::{FLOOR_LAYER, PIECE_LAYER, PendingPhysicsDespawn, PhysicsRoomEntity, PhysicsRoomFloor, retire_physics_entity};
use crate::motion::{DebrisMotion, DebrisMotionSet, GRAVITY};

const MAX_RIGID_PIECES: usize = 4;
const MAX_ROOM_BOXES: usize = 8;

#[derive(Component)]
pub(super) struct RigidPiece {
    owner: Entity,
    revision: GeometryRevision,
    room_size: Vec2,
}

#[derive(Component)]
struct RigidFloor(GeometryRevision);

#[derive(SystemParam)]
struct RigidRooms<'w, 's> {
    settings: Res<'w, PhysicsSandboxSettings>,
    quality: Option<Res<'w, ResolvedVisualQuality>>,
    clock: Res<'w, ClockState>,
    pace: RoomFreeze<'w, 's>,
    collision: CollisionWorld<'w, 's>,
}

impl RigidRooms<'_, '_> {
    fn support(&self, room: &InRoomInstance) -> Option<(&ae::World, GeometryRevision)> {
        if !self.settings.debris_enabled || !self.settings.rigid_debris
            || !self.settings.static_room_colliders
            || self.clock.time_scale != 1.0
            || self.pace.scale_in(Some(room.0)) != 1.0
            || self.quality.as_ref().is_some_and(|quality| {
                matches!(quality.profile, VisualQualityProfile::Potato | VisualQualityProfile::Low)
            })
        {
            return None;
        }
        let collision = self.collision.room(Some(room))?;
        let revision = collision.geometry_revision();
        let authored = collision.authored_solids()?;
        (authored.chains.is_empty() && authored.blocks.len() <= MAX_ROOM_BOXES
            && authored.blocks.iter().all(|block| block.kind == ae::BlockKind::Solid
                && block.velocity == Vec2::ZERO && block.aabb.half_size().min_element() > 0.0))
            .then_some((authored, revision))
    }
}

pub(super) fn install(app: &mut App) {
    app.add_systems(PostUpdate, attach.run_if(|settings: Res<PhysicsSandboxSettings>| settings.rigid_debris))
        .add_systems(FixedPostUpdate, validate_and_accelerate.before(PhysicsSystems::First)
            .run_if(any_with_component::<RigidPiece>.or_else(any_with_component::<RigidFloor>)))
        .add_systems(Update, copy_poses.before(DebrisMotionSet).run_if(any_with_component::<RigidPiece>));
}

fn attach(
    mut commands: Commands,
    rooms: RigidRooms,
    mut pieces: Query<(Entity, &mut DebrisMotion, &InRoomInstance, Option<&SessionScopedEntity>), Added<DebrisMotion>>,
    bodies: Query<(), With<RigidPiece>>,
    floors: Query<(&InRoomInstance, &RigidFloor), Without<PendingPhysicsDespawn>>,
) {
    let mut available = MAX_RIGID_PIECES.saturating_sub(bodies.iter().count());
    let mut floored: Vec<_> = floors.iter().map(|(room, floor)| (room.0, floor.0)).collect();
    for (entity, mut piece, room, session) in &mut pieces {
        if available == 0 {
            break;
        }
        if piece.rigid_body.is_some() || piece.depth_lane != 0 || piece.radius < 2.0 || piece.needs_swept_shape() {
            continue;
        }
        let Some((world, revision)) = rooms.support(room) else { continue };
        let scope = SessionSpawnScope::new(session.map(|scope| scope.0)).in_room(Some(room.0));
        if !world.blocks.is_empty() && !floored.contains(&(room.0, revision)) {
            let boxes = world.blocks.iter().map(|block| {
                let size = block.aabb.half_size() * 2.0;
                let center = world_to_bevy(world, block.aabb.center(), 0.0).truncate();
                (center, Rotation::IDENTITY, Collider::rectangle(size.x, size.y))
            }).collect();
            commands.spawn_session_scoped(scope, (
                Transform::default(), RigidBody::Static, Collider::compound(boxes),
                CollisionLayers::from_bits(FLOOR_LAYER, PIECE_LAYER), ActiveCollisionHooks::FILTER_PAIRS,
                RoomVisual, PhysicsRoomEntity, PhysicsRoomFloor, RigidFloor(revision),
            ));
            floored.push((room.0, revision));
        }
        let position = world_to_bevy(world, piece.pos, 0.0);
        let rotation = Quat::from_rotation_z(-piece.angle);
        let size = piece.radius * std::f32::consts::SQRT_2;
        let body = commands.spawn_session_scoped(scope, (
            Transform::from_translation(position).with_rotation(rotation),
            Position(position.truncate()), Rotation::radians(-piece.angle), RigidBody::Dynamic,
            Collider::rectangle(size, size), CollisionLayers::from_bits(PIECE_LAYER, FLOOR_LAYER),
            ActiveCollisionHooks::FILTER_PAIRS, GravityScale(0.0), Restitution::new(piece.restitution),
            LinearVelocity(Vec2::new(piece.velocity.x, -piece.velocity.y)), AngularVelocity(-piece.angular_speed),
            SweptCcd { include_dynamic: false, ..SweptCcd::NON_LINEAR },
            RoomVisual, PhysicsRoomEntity, RigidPiece { owner: entity, revision, room_size: world.size },
        )).id();
        available -= 1;
        piece.rigid_body = Some(body);
    }
}

type RigidBodies<'w, 's> = Query<'w, 's, (
    Entity, &'static RigidPiece, &'static InRoomInstance, Forces,
), Without<PendingPhysicsDespawn>>;

fn validate_and_accelerate(
    mut commands: Commands,
    rooms: RigidRooms,
    gravity: GravityCtx,
    mut bodies: RigidBodies,
    mut pieces: Query<&mut DebrisMotion>,
    floors: Query<(Entity, &InRoomInstance, &RigidFloor), Without<PendingPhysicsDespawn>>,
) {
    let mut active = Vec::new();
    for (entity, rigid, room, mut forces) in &mut bodies {
        if let Ok(mut piece) = pieces.get_mut(rigid.owner) {
            if piece.rigid_body == Some(entity) {
                if rooms.support(room).is_some_and(|(_, revision)| revision == rigid.revision) {
                    let point = bevy_size_to_world(rigid.room_size, forces.position().0);
                    let down = gravity.dir_at(Some(room.0), point);
                    forces.apply_linear_acceleration(Vec2::new(down.x, -down.y) * GRAVITY);
                    active.push((room.0, rigid.revision));
                    continue;
                }
                write_pose(&mut piece, rigid.room_size, forces.position().0, forces.rotation().as_radians(),
                    forces.linear_velocity(), forces.angular_velocity());
                piece.rigid_body = None;
            }
        }
        retire_physics_entity(&mut commands, entity);
    }
    for (entity, room, floor) in &floors {
        if !active.contains(&(room.0, floor.0)) {
            retire_physics_entity(&mut commands, entity);
        }
    }
}

fn copy_poses(
    bodies: Query<(Entity, &RigidPiece, &Position, &Rotation, &LinearVelocity, &AngularVelocity), Without<PendingPhysicsDespawn>>,
    mut pieces: Query<&mut DebrisMotion>,
) {
    for (entity, rigid, position, rotation, velocity, spin) in &bodies {
        if let Ok(mut piece) = pieces.get_mut(rigid.owner) {
            if piece.rigid_body == Some(entity) {
                write_pose(&mut piece, rigid.room_size, position.0, rotation.as_radians(), velocity.0, spin.0);
            }
        }
    }
}

fn write_pose(
    piece: &mut DebrisMotion, room_size: Vec2, pos: Vec2, angle: f32, velocity: Vec2, spin: f32,
) {
    piece.pos = bevy_size_to_world(room_size, pos);
    piece.angle = -angle;
    piece.velocity = Vec2::new(velocity.x, -velocity.y);
    piece.angular_speed = -spin;
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambition_platformer2d_shared_tangle::{
        feature_overlay::FeatureEcsWorldOverlay,
        gravity::GravityZones,
        lifecycle::{LiveRoomInstance, RoomInstanceRoot, RoomWrite, retract_room_writes},
    };
    use ambition_vfx::vfx::FractureVisual;
    use crate::{AmbitionPhysicsPlugin, motion::{enable_rigid_debris, install_debris_motion}, recipe::DebrisChip};
    use std::time::Duration;

    fn app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, TransformPlugin, AssetPlugin::default(), bevy::mesh::MeshPlugin, AmbitionPhysicsPlugin));
        app.init_resource::<ClockState>();
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / 60.0)));
        install_debris_motion(&mut app);
        enable_rigid_debris(&mut app);
        app.finish();
        app.cleanup();
        app.update();
        app
    }

    fn room(app: &mut App, id: LiveRoomInstance, blocks: Vec<ae::Block>) -> Entity {
        app.world_mut().spawn((RoomInstanceRoot, id,
            ae::RoomGeometry(ae::World::new("rigid", Vec2::splat(320.0), Vec2::ZERO, blocks)),
        )).id()
    }

    fn launch(app: &mut App, room: LiveRoomInstance, at: Vec2, velocity: Vec2) -> Entity {
        let motion = DebrisMotion::from_chip(at, &DebrisChip {
            size: Vec2::splat(10.0), velocity, spin: 6.0, lifetime: 0.85,
        });
        app.world_mut().spawn((InRoomInstance(room), motion, FractureVisual(RoomWrite { room, tick: 2 }))).id()
    }

    fn step(app: &mut App, frames: usize) {
        for _ in 0..frames {
            app.update();
        }
    }

    fn pose(app: &App, entity: Entity) -> &DebrisMotion {
        app.world().get::<DebrisMotion>(entity).unwrap()
    }

    #[test]
    fn rigid_contacts_use_the_rooms_own_floor_and_fall_back_when_it_is_removed() {
        let mut app = app();
        let a = LiveRoomInstance::ACTIVATION;
        let b = a.next();
        let floor = ae::Block::solid("floor", Vec2::new(0.0, 150.0), Vec2::new(320.0, 2.0));
        let root = room(&mut app, a, vec![floor]);
        room(&mut app, b, Vec::new());
        let a_piece = launch(&mut app, a, Vec2::new(140.0, 100.0), Vec2::new(0.0, 680.0));
        let b_piece = launch(&mut app, b, Vec2::new(140.0, 100.0), Vec2::new(0.0, 680.0));
        step(&mut app, 13);
        assert!(pose(&app, a_piece).is_rigid());
        assert!(pose(&app, b_piece).is_rigid());
        assert!(pose(&app, a_piece).pos.y < 151.0);
        assert!(pose(&app, b_piece).pos.y > 200.0);

        app.world_mut().entity_mut(root).insert(FeatureEcsWorldOverlay {
            removed_block_names: vec!["floor".into()], ..Default::default()
        });
        step(&mut app, 23);
        assert!(!pose(&app, a_piece).is_rigid());
        assert!(pose(&app, a_piece).pos.y > 151.0);
    }

    #[test]
    fn rigid_motion_uses_room_gravity_and_the_common_room_retractor() {
        let mut app = app();
        let a = LiveRoomInstance::ACTIVATION;
        let b = a.next();
        room(&mut app, a, Vec::new());
        room(&mut app, b, Vec::new());
        app.insert_resource(GravityZones {
            zones: vec![(ae::Aabb::new(Vec2::new(126.0, 150.0), Vec2::new(50.0, 60.0)), Vec2::X, Some(a))],
        });
        let start = Vec2::splat(150.0);
        let a_piece = launch(&mut app, a, start, Vec2::ZERO);
        let b_piece = launch(&mut app, b, start, Vec2::ZERO);
        step(&mut app, 12);
        let a_body = pose(&app, a_piece).rigid_body.unwrap();
        let b_body = pose(&app, b_piece).rigid_body.unwrap();
        assert!(pose(&app, a_piece).pos.x > start.x + 8.0);
        assert!((pose(&app, a_piece).pos.y - start.y).abs() < 0.1);
        assert!(pose(&app, b_piece).pos.y > start.y + 8.0);
        step(&mut app, 12);
        assert!(pose(&app, a_piece).pos.x > 176.0);
        assert!(pose(&app, a_piece).pos.y > start.y + 4.0);

        retract_room_writes(app.world_mut(), a, 1);
        assert!(app.world().get_entity(a_piece).is_err());
        assert!(app.world().get::<PendingPhysicsDespawn>(a_body).is_some());
        assert!(app.world().get::<PendingPhysicsDespawn>(b_body).is_none());
        assert!(pose(&app, b_piece).is_rigid());
        step(&mut app, 72);
        assert!(app.world().get_entity(b_piece).is_err());
        assert!(app.world().get_entity(a_body).is_err());
        assert!(app.world().get_entity(b_body).is_err());
    }

    #[test]
    fn rigid_admission_leaves_other_pieces_in_the_swept_backend() {
        let mut app = app();
        let a = LiveRoomInstance::ACTIVATION;
        let b = a.next();
        room(&mut app, a, vec![ae::Block::one_way("ledge", Vec2::new(0.0, 150.0), Vec2::new(320.0, 2.0))]);
        room(&mut app, b, Vec::new());
        let unsupported = launch(&mut app, a, Vec2::splat(100.0), Vec2::ZERO);
        let pieces: Vec<_> = (0..9).map(|_| launch(&mut app, b, Vec2::splat(100.0), Vec2::ZERO)).collect();
        step(&mut app, 3);
        assert!(!pose(&app, unsupported).is_rigid());
        assert_eq!(pieces.iter().filter(|&&piece| pose(&app, piece).is_rigid()).count(), MAX_RIGID_PIECES);
        app.world_mut().resource_mut::<ClockState>().time_scale = 0.5;
        step(&mut app, 3);
        assert!(pieces.iter().all(|&piece| !pose(&app, piece).is_rigid()));
    }
}
