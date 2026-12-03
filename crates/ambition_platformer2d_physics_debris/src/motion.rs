//! Room-owned motion for short-lived pieces.

use ambition_platformer2d_core::{AabbExt, movement::sweep_ball_in_lane, sim_random::sim_random};
use ambition_platformer2d_shared_tangle::gravity::GravityCtx;
use ambition_platformer2d_shared_tangle::lifecycle::{
    InRoomInstance, RoomFreeze, register_room_write_retractor,
};
use ambition_platformer2d_world::collision::{CollisionWorld, ComposedRooms};
use ambition_time::{PresentationTime, WorldTime};
use crate::recipe::DebrisChip;
use ambition_vfx::vfx::{BreakMotion, Fracture, FractureSource, FractureVisual};
use bevy::prelude::*;

const STEP: f32 = 1.0 / 120.0;
const MAX_STEPS: usize = 6;
const MAX_CONTACTS: usize = 3;
pub(crate) const GRAVITY: f32 = 1250.0;
const SKIN: f32 = 0.12;
const REST_SKIN: f32 = 0.025;

/// Motion in room coordinates, with positive Y down.
#[derive(Component)]
pub struct DebrisMotion {
    pub pos: Vec2,
    pub velocity: Vec2,
    pub angle: f32,
    pub angular_speed: f32,
    pub remaining: f32,
    pub(crate) radius: f32,
    pub(crate) restitution: f32,
    pub(crate) depth_lane: i8,
    remainder: f32,
    pub(crate) rigid_body: Option<Entity>,
}

impl DebrisMotion {
    pub fn from_chip(pos: Vec2, chip: &DebrisChip) -> Self {
        Self {
            pos,
            velocity: chip.velocity,
            angle: 0.0,
            angular_speed: chip.spin,
            remaining: chip.lifetime,
            radius: (chip.size.x * chip.size.y).sqrt().max(1.0) * 0.48,
            restitution: 0.16,
            depth_lane: 0,
            remainder: 0.0,
            rigid_body: None,
        }
    }

    pub fn from_fracture(fracture: &Fracture, key: usize, pos: Vec2, radius: f32) -> Self {
        const JITTER_DOMAIN: u64 = 0x1734_0000_F3A1_0004;
        let bits = sim_random(JITTER_DOMAIN, fracture.launch_seed, key as u64, 0);
        let jitter = ((bits >> 40) as f32) * (1.0 / 16_777_216.0);
        let spin_sign = if bits & 1 == 0 { -1.0 } else { 1.0 };
        let direction = fracture.direction();
        let down = fracture.gravity_dir();
        let strength = match &fracture.source {
            FractureSource::Breakable(source) => source.blow.strength.clamp(0.45, 1.6),
            FractureSource::Prop(_) | FractureSource::Synthetic => 1.0,
        };
        let scatter = (pos - fracture.bounds.center()).normalize_or_zero() * (65.0 + jitter * 55.0);
        let launch = match fracture.motion {
            BreakMotion::Collapse => direction * 65.0,
            _ => direction * (85.0 + strength * 85.0) - down * 115.0,
        };
        Self {
            pos,
            velocity: launch + scatter,
            angle: 0.0,
            angular_speed: spin_sign * fracture.material.spin * (0.5 + jitter * 0.6),
            remaining: 1.15,
            radius: radius.clamp(1.0, 12.0),
            restitution: fracture.material.bounce.clamp(0.0, 0.65),
            depth_lane: fracture.depth_lane,
            remainder: 0.0,
            rigid_body: None,
        }
    }

    pub fn opacity(&self) -> f32 {
        (self.remaining / 0.28).clamp(0.0, 1.0)
    }

    pub fn is_rigid(&self) -> bool {
        self.rigid_body.is_some()
    }

    pub fn retire(&self, commands: &mut Commands, entity: Entity) {
        if let Some(body) = self.rigid_body {
            crate::retire_physics_entity(commands, body);
        }
        commands.entity(entity).try_despawn();
    }

    fn step(&mut self, room: &ambition_platformer2d_core::World, down: Vec2, sim_dt: f32) {
        self.velocity += down * (GRAVITY * STEP);
        self.angle += self.angular_speed * STEP;
        let mut time_left = STEP;
        for _ in 0..MAX_CONTACTS {
            let travel = self.velocity * time_left;
            let Some(hit) = sweep_ball_in_lane(room, self.pos, self.radius, travel, down, self.depth_lane) else {
                self.pos += travel;
                break;
            };
            let support_speed = (hit.surface_delta / sim_dt).clamp_length_max(550.0);
            let relative = self.velocity - support_speed;
            let normal_speed = relative.dot(hit.normal);
            let rests = hit.normal.dot(down) < -0.55 && (-48.0..0.0).contains(&normal_speed);
            let skin = if rests { REST_SKIN } else { SKIN };
            self.pos += travel * hit.toi + hit.normal * skin;
            time_left *= 1.0 - hit.toi;
            if normal_speed < 0.0 {
                let tangent = relative - hit.normal * normal_speed;
                let bounce = if rests { 0.0 } else { -normal_speed * self.restitution };
                self.velocity = support_speed + tangent * if rests { 0.68 } else { 0.83 };
                self.velocity += hit.normal * bounce;
                self.angular_speed *= if rests { 0.54 } else { 0.79 };
            }
            if time_left <= 1.0e-5 {
                break;
            }
        }
    }
}

#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub struct DebrisMotionSet;

/// Enable rigid motion for an app with the optional physics plugin.
#[cfg(feature = "physics_debris")]
pub fn enable_rigid_debris(app: &mut App) {
    app.init_resource::<ambition_platformer2d_shared_tangle::physics::PhysicsSandboxSettings>()
        .init_resource::<ambition_time::ClockState>();
    app.world_mut().resource_mut::<ambition_platformer2d_shared_tangle::physics::PhysicsSandboxSettings>()
        .rigid_debris = true;
}

/// Install updates and retraction for the cheap motion backend.
pub fn install_debris_motion(app: &mut App) {
    use ambition_platformer2d_shared_tangle::physics::PhysicsSandboxSettings;
    use ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase;
    app.init_resource::<PhysicsSandboxSettings>();
    app.world_mut().resource_mut::<PhysicsSandboxSettings>().swept_presentation = true;
    app.add_systems(
        Update,
        advance
            .in_set(DebrisMotionSet)
            .after(Platformer2dSimulationPhase::CoreSimulation)
            .run_if(any_with_component::<DebrisMotion>),
    );
    register_room_write_retractor(app, "presentation.debris_motion", |world, room, tick| {
        let mut pieces = world.query::<(Entity, &FractureVisual, &DebrisMotion)>();
        let removed: Vec<_> = pieces.iter(world)
            .filter(|(_, stamp, _)| stamp.0.retracted_by(room, tick))
            .map(|(entity, _, motion)| (entity, motion.rigid_body))
            .collect();
        for (entity, body) in removed {
            if let Some(body) = body {
                crate::retire_physics_entity(&mut world.commands(), body);
            }
            world.despawn(entity);
        }
        world.flush();
    });
}

fn advance(
    mut commands: Commands,
    clock: PresentationTime,
    pace: RoomFreeze,
    simulation_time: Option<Res<WorldTime>>,
    collision: CollisionWorld,
    gravity: GravityCtx,
    mut pieces: Query<(Entity, &InRoomInstance, &mut DebrisMotion)>,
) {
    let frame_dt = clock.scaled_dt();
    if frame_dt <= 0.0 {
        return;
    }
    let sim_dt = simulation_time.as_deref().map_or(1.0 / 60.0, WorldTime::sim_dt).max(1.0e-4);
    let mut rooms = ComposedRooms::default();
    for (entity, room, mut piece) in &mut pieces {
        let Some(solids) = rooms.solids(&collision, Some(room)) else {
            piece.retire(&mut commands, entity);
            continue;
        };
        let dt = frame_dt * pace.scale_of(entity);
        if dt <= 0.0 {
            continue;
        }
        piece.remainder = (piece.remainder + dt).min(MAX_STEPS as f32 * STEP);
        let steps = (piece.remainder / STEP) as usize;
        if piece.rigid_body.is_none() {
            for _ in 0..steps {
                let down = gravity.dir_at(Some(room.0), piece.pos);
                piece.step(solids, down, sim_dt);
            }
        }
        let elapsed = steps as f32 * STEP;
        piece.remainder -= elapsed;
        piece.remaining -= elapsed;
        let margin = Vec2::splat(120.0);
        if piece.pos.cmplt(-margin).any() || piece.pos.cmpgt(solids.size + margin).any() {
            piece.remaining = piece.remaining.min(0.12);
        }
        if piece.remaining <= 0.0 {
            piece.retire(&mut commands, entity);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambition_platformer2d_core as ae;

    fn piece(pos: Vec2, velocity: Vec2, depth_lane: i8) -> DebrisMotion {
        DebrisMotion {
            pos, velocity, angle: 0.0, angular_speed: 7.0, remaining: 1.15,
            radius: 4.0, restitution: 0.32, depth_lane, remainder: 0.0, rigid_body: None,
        }
    }

    fn room(blocks: Vec<ae::Block>) -> ae::World {
        ae::World::new("debris", Vec2::splat(320.0), Vec2::ZERO, blocks)
    }

    #[test]
    fn debris_bounces_on_a_thin_floor_and_loses_energy() {
        let floor = room(vec![ae::Block::solid("floor", Vec2::new(0.0, 150.0), Vec2::new(320.0, 2.0))]);
        let empty = room(Vec::new());
        let mut falling = piece(Vec2::new(110.0, 110.0), Vec2::new(0.0, 725.0), 0);
        let mut control = piece(falling.pos, falling.velocity, 0);
        let mut bounced = false;
        for _ in 0..89 {
            falling.step(&floor, Vec2::Y, 1.0 / 60.0);
            bounced |= falling.velocity.y < -20.0;
            assert!(falling.pos.y + falling.radius <= 150.001);
        }
        for _ in 0..24 {
            control.step(&empty, Vec2::Y, 1.0 / 60.0);
        }
        assert!(bounced);
        assert!(control.pos.y > 150.0);
        assert!((145.0..146.01).contains(&falling.pos.y));
        assert!(falling.velocity.length() < 5.0);
        assert!(falling.angular_speed.abs() < 1.0);
    }

    #[test]
    fn debris_enters_one_way_support_from_the_side_that_faces_gravity() {
        let space = room(vec![ae::Block::one_way("ledge", Vec2::new(0.0, 148.0), Vec2::new(320.0, 2.0))]);
        let mut above = piece(Vec2::new(72.0, 100.0), Vec2::ZERO, 0);
        let mut below = piece(Vec2::new(72.0, 167.0), Vec2::new(0.0, -525.0), 0);
        let mut reflected = piece(Vec2::new(72.0, 185.0), Vec2::NEG_Y * 425.0, 0);
        for _ in 0..28 {
            above.step(&space, Vec2::Y, 1.0 / 60.0);
            below.step(&space, Vec2::Y, 1.0 / 60.0);
            reflected.step(&space, Vec2::NEG_Y, 1.0 / 60.0);
            assert!(above.pos.y + above.radius <= 148.001);
            assert!(reflected.pos.y - reflected.radius >= 149.999);
        }
        assert!(below.pos.y < 130.0);
    }

    #[test]
    fn debris_meets_a_moving_slope_only_on_its_lane() {
        let mut space = room(Vec::new());
        let mut slope = ae::SurfaceChain::open("slope", vec![Vec2::new(12.0, 155.0), Vec2::new(220.0, 108.0)])
            .with_segment_depths(vec![1]);
        slope.velocity = Vec2::new(1.0, 0.0);
        space.chains = vec![slope].into();
        let mut in_lane = piece(Vec2::new(96.0, 100.0), Vec2::new(0.0, 500.0), 1);
        let mut other_lane = piece(in_lane.pos, in_lane.velocity, 2);
        let mut contact = false;
        for _ in 0..25 {
            in_lane.step(&space, Vec2::Y, 1.0 / 60.0);
            other_lane.step(&space, Vec2::Y, 1.0 / 60.0);
            contact |= in_lane.velocity.y < 0.0 && in_lane.velocity.x != 0.0;
        }
        assert!(contact);
        assert!(other_lane.pos.y > 155.0);
        assert!(in_lane.pos.y < other_lane.pos.y);
    }

    #[test]
    fn debris_uses_the_current_overlay_and_gravity_of_its_live_room() {
        use ambition_platformer2d_shared_tangle::feature_overlay::FeatureEcsWorldOverlay;
        use ambition_platformer2d_shared_tangle::gravity::BaseGravity;
        use ambition_platformer2d_shared_tangle::lifecycle::{LiveRoomInstance, RoomInstanceRoot};
        use ambition_time::ClockState;
        use bevy::time::TimeUpdateStrategy;
        use std::time::Duration;

        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(1.0 / 60.0)));
        app.init_resource::<ClockState>();
        install_debris_motion(&mut app);

        let a = LiveRoomInstance::ACTIVATION;
        let b = a.next();
        app.insert_resource(BaseGravity::in_room(Some(b), Vec2::NEG_Y));
        let floor = ae::Block::solid("floor", Vec2::new(0.0, 145.0), Vec2::new(320.0, 8.0));
        let ceiling = ae::Block::solid("ceiling", Vec2::new(0.0, 70.0), Vec2::new(320.0, 8.0));
        let first = app.world_mut().spawn((a, RoomInstanceRoot, ae::RoomGeometry(room(Vec::new())),
            FeatureEcsWorldOverlay { blocks: vec![floor], ..Default::default() })).id();
        app.world_mut().spawn((b, RoomInstanceRoot, ae::RoomGeometry(room(Vec::new())),
            FeatureEcsWorldOverlay { blocks: vec![ceiling], ..Default::default() }));
        let at = Vec2::new(84.0, 110.0);
        let a_piece = app.world_mut().spawn((InRoomInstance(a), piece(at, Vec2::ZERO, 0))).id();
        let b_piece = app.world_mut().spawn((InRoomInstance(b), piece(at, Vec2::ZERO, 0))).id();

        for _ in 0..26 {
            app.update();
        }
        let pos = |app: &App, entity| app.world().get::<DebrisMotion>(entity).unwrap().pos.y;
        assert!((130.0..=141.0).contains(&pos(&app, a_piece)));
        assert!((82.0..=96.0).contains(&pos(&app, b_piece)));
        let before_pause = [pos(&app, a_piece), pos(&app, b_piece)];
        let age = |app: &App| app.world().get::<DebrisMotion>(a_piece).unwrap().remaining;
        let before_step = age(&app);
        app.world_mut().resource_mut::<ClockState>().time_scale = 0.0;
        for _ in 0..8 {
            app.update();
        }
        assert_eq!([pos(&app, a_piece), pos(&app, b_piece)], before_pause);
        assert_eq!(age(&app), before_step);
        app.world_mut().resource_mut::<ClockState>().time_scale = 1.0;
        app.update();
        let after_step = age(&app);
        assert!(after_step < before_step && before_step - after_step <= 3.0 * STEP);
        app.world_mut().resource_mut::<ClockState>().time_scale = 0.0;
        app.update();
        assert_eq!(age(&app), after_step);
        app.world_mut().resource_mut::<ClockState>().time_scale = 1.0;
        app.world_mut().get_mut::<FeatureEcsWorldOverlay>(first).unwrap().blocks.clear();
        for _ in 0..14 {
            app.update();
        }
        assert!(pos(&app, a_piece) > 150.0);
        assert!(pos(&app, b_piece) >= 82.0);
    }
}
