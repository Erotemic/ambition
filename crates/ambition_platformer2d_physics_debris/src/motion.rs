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
const REST_CHECK: f32 = 0.10;
/// How far under a new piece its support can be, px: a tall body that breaks
/// or a rider in the middle of a jump.
const BOARD_REACH: f32 = 160.0;
/// Side-to-side speed of a fluttering piece at `flutter` 1, px/s, once it
/// sinks freely.
const FLUTTER_SLIDE: f32 = 46.0;
/// The rock that goes with the slide, rad/s² at `flutter` 1.
const FLUTTER_ROCK: f32 = 14.0;
/// Extra drag on falling, per second at `flutter` 1: a light blade sinks.
const FLUTTER_SINK_DRAG: f32 = 2.2;

#[derive(Clone, Copy, Default)]
struct SupportShape {
    ends: [Vec2; 2],
}

impl SupportShape {
    fn from_outline(vertices: &[Vec2], fallback: f32) -> (Self, f32) {
        if vertices.len() < 3 {
            return (Self::default(), fallback);
        }
        let mean = vertices.iter().copied().sum::<Vec2>() / vertices.len() as f32;
        let mut xx = 0.0;
        let mut xy = 0.0;
        let mut yy = 0.0;
        for point in vertices.iter().map(|&p| p - mean) {
            xx += point.x * point.x;
            xy += point.x * point.y;
            yy += point.y * point.y;
        }
        let axis = Vec2::from_angle(0.5 * (2.0 * xy).atan2(xx - yy));
        let side = axis.perp();
        let mut extent = Rect { min: Vec2::splat(f32::INFINITY), max: Vec2::splat(f32::NEG_INFINITY) };
        for &vertex in vertices {
            let local = Vec2::new(vertex.dot(axis), vertex.dot(side));
            extent.min = extent.min.min(local);
            extent.max = extent.max.max(local);
        }
        if !extent.min.is_finite() || !extent.max.is_finite() {
            return (Self::default(), fallback);
        }
        let r = (extent.height() * 0.5).clamp(0.75, 16.0);
        if extent.width() < r * 2.7 {
            return (Self::default(), (extent.width().min(extent.height()) * 0.46).clamp(0.75, 16.0));
        }
        let center = side * extent.center().y;
        (Self { ends: [axis * (extent.min.x + r) + center, axis * (extent.max.x - r) + center] }, r)
    }

    fn points(self) -> impl Iterator<Item = Vec2> {
        [Vec2::ZERO, self.ends[0], self.ends[1]].into_iter()
            .enumerate().filter_map(|(i, v)| (i == 0 || v != Vec2::ZERO).then_some(v))
    }
}

#[derive(Clone, Copy)]
struct Rest {
    down: Vec2,
    check_in: f32,
}

#[derive(Clone, Copy)]
pub struct DebrisContact {
    pub cue: ambition_sfx::SfxId,
    pub burst: u64,
    pub strength: f32,
}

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
    support: SupportShape,
    drag: f32,
    gravity_scale: f32,
    rest: Option<Rest>,
    cue: Option<ambition_sfx::SfxId>,
    contact: Option<DebrisContact>,
    sound_burst: u64,
    flutter: Flutter,
    dissolve_lifetime: f32,
    /// It has not yet taken the motion of what is under it ([`Self::board`]).
    new: bool,
}

/// A light piece's drift while it falls: a slide from side to side and the
/// rock that goes with it, on its own rate and phase.
#[derive(Clone, Copy, Default)]
struct Flutter {
    strength: f32,
    rate: f32,
    phase: f32,
    age: f32,
    /// The slide speed added on the last step, taken back on the next: the
    /// slide swings about the fall line, it never builds into a drift.
    slide: f32,
}

impl Flutter {
    fn seeded(strength: f32, bits: u64) -> Self {
        let unit = |shift: u32| ((bits >> shift) & 0xffff) as f32 / 65_535.0;
        Self { strength, rate: 5.5 + 4.5 * unit(8), phase: std::f32::consts::TAU * unit(24), age: 0.0, slide: 0.0 }
    }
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
            support: SupportShape::default(),
            drag: 0.15,
            gravity_scale: 1.0,
            rest: None,
            cue: None,
            contact: None,
            sound_burst: 0,
            flutter: Flutter::default(),
            dissolve_lifetime: 0.0,
            new: true,
        }
    }

    pub fn from_fracture(fracture: &Fracture, key: usize, pos: Vec2, radius: f32) -> Self {
        const JITTER_DOMAIN: u64 = 0x1734_0000_F3A1_0004;
        let bits = sim_random(JITTER_DOMAIN, fracture.launch_seed, key as u64, 0);
        let jitter = ((bits >> 40) as f32) * (1.0 / 16_777_216.0);
        let spin_sign = if bits & 1 == 0 { -1.0 } else { 1.0 };
        let direction = fracture.direction();
        let down = fracture.gravity_dir();
        let (strength, impulse) = match &fracture.source {
            FractureSource::Breakable(source) => (
                source.blow.strength.clamp(0.45, 1.6),
                source.blow.launch.unwrap_or(direction),
            ),
            FractureSource::Prop(_) | FractureSource::Actor { .. } | FractureSource::Synthetic => (1.0, direction),
        };
        let contact = fracture.dust_origin();
        let lever = pos - contact;
        let reach = fracture.bounds.half_size().length().max(8.0);
        let nearness = 1.0 - (lever.length() / (reach * 2.0)).clamp(0.0, 1.0);
        let drive = fracture.material.drive * (0.66 + 0.34 * nearness);
        let spread = lever.normalize_or_zero() * (18.0 + jitter * 26.0) * drive;
        let flutters = fracture.material.flutter > 0.0;
        let toss = ((sim_random(JITTER_DOMAIN, fracture.launch_seed, key as u64, 1) >> 40) as f32) * (1.0 / 16_777_216.0);
        let launch = match fracture.motion {
            BreakMotion::Collapse => direction * (6.0 + jitter * 12.0),
            // Cut light pieces (grass) are thrown up and along the swing, each
            // its own way, as a mown tuft sprays.
            BreakMotion::Cut { .. } if flutters => {
                let fan = ((sim_random(JITTER_DOMAIN, fracture.launch_seed, key as u64, 2) >> 40) as f32)
                    * (1.0 / 16_777_216.0) - 0.5;
                let throw = direction * (45.0 + 50.0 * strength) * drive * (0.5 + jitter) - down * (35.0 + 75.0 * toss);
                Vec2::from_angle(fan * 1.1).rotate(throw)
            }
            BreakMotion::Cut { .. } => direction * (35.0 + 36.0 * strength) * drive + down * 14.0,
            BreakMotion::Strike { .. } => {
                impulse * (35.0 + 115.0 * strength) * drive - down * (24.0 * (1.0 - direction.dot(down).abs()))
            }
            BreakMotion::Script => direction * 40.0 * drive,
        };
        let variation = (jitter - 0.5) * 0.7;
        let spin = match fracture.motion {
            BreakMotion::Collapse => 0.18 * spin_sign,
            _ => (direction.perp_dot(lever) / reach + variation).clamp(-1.3, 1.3),
        };
        let dissolve_lifetime = fracture.material.dissolve_seconds * (0.72 + 0.28 * toss);
        let velocity = if dissolve_lifetime > 0.0 {
            // Use the room's up direction, not a fixed screen direction.
            // Preserve the source coordinates at the instant of fracture.
            let radial = (pos - fracture.bounds.center()).normalize_or_zero();
            (radial * (20.0 + 42.0 * jitter) + direction * 14.0 - down * (24.0 + 34.0 * toss)) * fracture.material.drive
        } else {
            launch + if matches!(fracture.motion, BreakMotion::Collapse | BreakMotion::Cut { .. }) {
                spread * 0.2
            } else {
                spread
            }
        };
        Self {
            pos,
            velocity,
            angle: 0.0,
            angular_speed: fracture.material.spin * spin,
            remaining: if dissolve_lifetime > 0.0 { dissolve_lifetime } else if fracture.material.drag > 1.0 { 2.7 } else { 4.5 },
            radius: radius.clamp(0.75, 16.0),
            restitution: fracture.material.bounce.clamp(0.0, 0.65),
            depth_lane: fracture.depth_lane,
            remainder: 0.0,
            rigid_body: None,
            support: SupportShape::default(),
            drag: fracture.material.drag,
            gravity_scale: fracture.material.gravity_scale,
            rest: None,
            cue: if dissolve_lifetime > 0.0 { None } else { fracture.landing },
            contact: None,
            sound_burst: fracture.launch_seed,
            flutter: Flutter::seeded(fracture.material.flutter, bits),
            dissolve_lifetime,
            new: true,
        }
    }

    /// Fit a small support shape in room coordinates relative to the pivot.
    pub fn with_outline(mut self, vertices: &[Vec2]) -> Self {
        (self.support, self.radius) = SupportShape::from_outline(vertices, self.radius);
        self
    }

    pub fn is_resting(&self) -> bool {
        self.rest.is_some()
    }

    pub fn take_contact(&mut self) -> Option<DebrisContact> {
        self.contact.take()
    }

    #[cfg(feature = "physics_debris")]
    pub(crate) fn needs_swept_shape(&self) -> bool {
        self.dissolve_lifetime > 0.0 || self.support.ends != [Vec2::ZERO; 2] || self.gravity_scale != 1.0
    }

    pub fn opacity(&self) -> f32 {
        let fade_s = if self.dissolve_lifetime > 0.0 { self.dissolve_lifetime * 0.65 } else { 0.28 };
        (self.remaining / fade_s).clamp(0.0, 1.0)
    }

    /// Scale around the existing piece pivot. Ordinary debris keeps its size.
    pub fn visual_scale(&self) -> f32 {
        if self.dissolve_lifetime <= 0.0 { return 1.0; }
        let t = (self.remaining / self.dissolve_lifetime).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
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

    /// A fluttering piece slides from side to side as it sinks, rocks with the
    /// slide, and sinks slower than it would fall. The slide grows with the
    /// fall, so a piece still rising from its toss arcs cleanly first.
    fn drift(&mut self, down: Vec2) {
        let flutter = &mut self.flutter;
        if flutter.strength <= 0.0 {
            return;
        }
        flutter.age += STEP;
        let wave = flutter.age * flutter.rate + flutter.phase;
        let sinking = self.velocity.dot(down).max(0.0);
        let slide = FLUTTER_SLIDE * flutter.strength * wave.sin() * (sinking / (sinking + 45.0));
        self.velocity += down.perp() * (slide - flutter.slide);
        flutter.slide = slide;
        self.velocity -= down * (sinking * (1.0 - 1.0 / (1.0 + FLUTTER_SINK_DRAG * flutter.strength * STEP)));
        self.angular_speed += FLUTTER_ROCK * flutter.strength * wave.cos() * STEP;
    }

    /// What breaks on a train goes with the train: a new piece starts with the
    /// motion of the first surface under it.
    fn board(&mut self, room: &ambition_platformer2d_core::World, down: Vec2, sim_dt: f32) {
        if let Some(hit) = sweep_ball_in_lane(room, self.pos, 1.0, down * BOARD_REACH, down, self.depth_lane) {
            self.velocity += (hit.surface_delta / sim_dt).clamp_length_max(550.0);
        }
    }

    fn step(&mut self, room: &ambition_platformer2d_core::World, down: Vec2, sim_dt: f32) {
        if std::mem::take(&mut self.new) {
            self.board(room, down, sim_dt);
        }
        if self.dissolve_lifetime > 0.0 {
            // Cellular material has no physical support or landing contact.
            self.velocity = self.velocity / (1.0 + self.drag * STEP);
            self.pos += self.velocity * STEP;
            self.angle += self.angular_speed * STEP;
            return;
        }
        if let Some(rest) = &mut self.rest {
            rest.check_in -= STEP;
            if rest.down.dot(down) > 0.995 {
                if rest.check_in > 0.0 {
                    return;
                }
                let rotation = Vec2::from_angle(self.angle);
                let support = self.support.points().filter_map(|point| {
                    sweep_ball_in_lane(room, self.pos + rotation.rotate(point), self.radius,
                        down * 0.9, down, self.depth_lane)
                }).filter(|hit| hit.normal.dot(down) < -0.55)
                    .min_by(|a, b| a.toi.total_cmp(&b.toi));
                if let Some(hit) = support {
                    if hit.surface_delta == Vec2::ZERO {
                        self.pos += down * (hit.toi * 0.9 - REST_SKIN).max(0.0);
                        rest.check_in = REST_CHECK;
                        return;
                    }
                    self.velocity = (hit.surface_delta / sim_dt).clamp_length_max(550.0);
                }
            }
            self.rest = None;
        }
        let damping = 1.0 / (1.0 + self.drag * STEP);
        self.velocity = self.velocity * damping + down * (GRAVITY * STEP * self.gravity_scale);
        self.angular_speed *= damping;
        self.drift(down);
        let mut time_left = STEP;
        for _ in 0..MAX_CONTACTS {
            let travel = self.velocity * time_left;
            let rotation = Vec2::from_angle(self.angle);
            let turn = self.angular_speed * time_left;
            let next_rotation = Vec2::from_angle(self.angle + turn);
            let first = self.support.points().filter_map(|point| {
                let arm = rotation.rotate(point);
                let delta = travel + next_rotation.rotate(point) - arm;
                sweep_ball_in_lane(room, self.pos + arm, self.radius, delta, down, self.depth_lane)
                    .map(|hit| (arm, hit))
            }).min_by(|(_, a), (_, b)| a.toi.total_cmp(&b.toi));
            let Some((arm, hit)) = first else {
                self.pos += travel;
                self.angle += turn;
                break;
            };
            let support_speed = (hit.surface_delta / sim_dt).clamp_length_max(550.0);
            let relative = self.velocity - support_speed + arm.perp() * self.angular_speed;
            let normal_speed = relative.dot(hit.normal);
            let grounded = hit.normal.dot(down) < -0.55;
            let settling = grounded && normal_speed > -48.0;
            let skin = if settling { REST_SKIN } else { SKIN };
            self.pos += travel * hit.toi + hit.normal * skin;
            self.angle += turn * hit.toi;
            time_left *= 1.0 - hit.toi;
            if normal_speed < 0.0 {
                let tangent = relative - hit.normal * normal_speed;
                let bounce = if settling { 0.0 } else { self.restitution };
                let torque = arm.perp_dot(hit.normal);
                let inertia = self.support.ends[0].length_squared()
                    .max(self.support.ends[1].length_squared()) * 0.52 + self.radius * self.radius;
                let impulse = -normal_speed * (1.0 + bounce) / (1.0 + torque * torque / inertia);
                self.velocity += hit.normal * impulse - tangent * if settling { 0.27 } else { 0.12 };
                self.angular_speed = (self.angular_speed + torque * impulse / inertia)
                    * if settling { 0.62 } else { 0.86 };
                if let Some(cue) = self.cue.filter(|_| normal_speed < -66.0) {
                    let strength = ((-normal_speed - 48.0) / 280.0).sqrt()
                        * (self.radius / 10.0).sqrt().clamp(0.28, 1.0) * 0.62;
                    self.contact = Some(DebrisContact {
                        cue, burst: self.sound_burst, strength: strength.clamp(0.0, 0.75),
                    });
                    self.cue = None;
                }
            }
            if settling && hit.surface_delta == Vec2::ZERO
                && self.velocity.length_squared() < 24.0 * 24.0 && self.angular_speed.abs() < 3.2
            {
                let span = Vec2::from_angle(self.angle).rotate(self.support.ends[1] - self.support.ends[0]);
                if arm != Vec2::ZERO && span.dot(hit.normal).abs() > 0.7 {
                    // Give the unsupported end time to lower before the piece sleeps.
                    let tangent = hit.normal.perp();
                    let tangent = if tangent.dot(span) < 0.0 { -tangent } else { tangent };
                    let correction = span.perp_dot(tangent).atan2(span.dot(tangent));
                    self.angular_speed = (correction * 16.0).clamp(-3.0, 3.0);
                    break;
                }
                if self.velocity.length_squared() < 10.0 * 10.0 && self.angular_speed.abs() < 0.6 {
                    self.velocity = Vec2::ZERO;
                    self.angular_speed = 0.0;
                    self.rest = Some(Rest { down, check_in: REST_CHECK });
                    break;
                }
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
            support: SupportShape::default(), drag: 0.0, gravity_scale: 1.0, rest: None, cue: None,
            contact: None, sound_burst: 0, flutter: Flutter::default(), dissolve_lifetime: 0.0, new: false,
        }
    }

    fn room(blocks: Vec<ae::Block>) -> ae::World {
        ae::World::new("debris", Vec2::splat(320.0), Vec2::ZERO, blocks)
    }

    #[test]
    fn dissolving_cells_use_local_up_and_shrink_without_landing() {
        let mut fracture = Fracture::synthetic(None,
            ae::Aabb::new(Vec2::new(160.0, 160.0), Vec2::splat(24.0)),
            BreakMotion::Script, 19, 1);
        fracture.down = Vec2::X;
        fracture.material.dissolve_seconds = 0.85;
        fracture.material.drag = 0.95;
        let at = fracture.bounds.center();
        let mut cell = DebrisMotion::from_fracture(&fracture, 0, at, 5.0);
        let mut other = DebrisMotion::from_fracture(&fracture, 1, at, 5.0);
        assert_eq!(cell.visual_scale(), 1.0);
        assert_eq!(cell.opacity(), 1.0);
        assert!(cell.velocity.x < 0.0);
        assert_ne!(cell.remaining, other.remaining);
        let wall = room(vec![ae::Block::solid("wall", Vec2::new(154.0, 0.0), Vec2::new(6.0, 320.0))]);
        for _ in 0..30 {
            cell.step(&wall, Vec2::X, 1.0/60.0);
            other.step(&wall, Vec2::Y, 1.0/60.0);
        }
        assert!(cell.pos.x < 154.0 && other.pos.x < 154.0);
        assert!(cell.take_contact().is_none());
        assert!(!cell.is_resting());
        cell.remaining = cell.dissolve_lifetime * 0.5;
        assert!((cell.visual_scale() - 0.5).abs() < 1e-6);
        assert!(cell.opacity() < 1.0);
        cell.remaining = 0.0;
        assert_eq!(cell.visual_scale(), 0.0);
        assert_eq!(cell.opacity(), 0.0);
        fracture.material.dissolve_seconds = 0.0;
        let normal = DebrisMotion::from_fracture(&fracture, 0, at, 5.0);
        assert_eq!(normal.visual_scale(), 1.0);
        assert_eq!(normal.remaining, 4.5);
    }

    /// A fluttering piece (a cut grass stalk) sinks slower than a rigid one
    /// of the same tuning and drifts both ways as it goes, instead of
    /// dropping straight.
    #[test]
    fn a_fluttering_piece_sinks_slower_and_drifts_from_side_to_side() {
        let empty = room(Vec::new());
        let mut rigid = piece(Vec2::new(160.0, 20.0), Vec2::ZERO, 0);
        rigid.drag = 3.0;
        rigid.gravity_scale = 0.45;
        rigid.remaining = 10.0;
        let mut leaf = piece(rigid.pos, rigid.velocity, 0);
        leaf.drag = rigid.drag;
        leaf.gravity_scale = rigid.gravity_scale;
        leaf.remaining = rigid.remaining;
        leaf.flutter = Flutter { strength: 1.0, rate: 7.0, phase: 0.0, age: 0.0, slide: 0.0 };
        let (mut left, mut right) = (0.0_f32, 0.0_f32);
        for _ in 0..120 {
            rigid.step(&empty, Vec2::Y, 1.0 / 60.0);
            leaf.step(&empty, Vec2::Y, 1.0 / 60.0);
            left = left.min(leaf.pos.x - 160.0);
            right = right.max(leaf.pos.x - 160.0);
        }
        assert!(leaf.pos.y < rigid.pos.y - 20.0, "leaf {} rigid {}", leaf.pos.y, rigid.pos.y);
        assert!(left < -1.0 && right > 1.0, "drifted only {left}..{right}");
        assert!((rigid.pos.x - 160.0).abs() < 1e-3, "the rigid piece stays on its line");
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
    fn a_long_piece_settles_as_a_capsule_and_wakes_when_support_is_removed() {
        let floor = room(vec![ae::Block::solid("floor", Vec2::new(0.0, 150.0), Vec2::new(320.0, 2.0))]);
        let mut bone = piece(Vec2::new(110.0, 100.0), Vec2::new(0.0, 60.0), 0)
            .with_outline(&[Vec2::new(-29.0, -3.0), Vec2::new(29.0, -3.0),
                Vec2::new(29.0, 3.0), Vec2::new(-29.0, 3.0)]);
        bone.angle = 0.36;
        for _ in 0..210 {
            bone.step(&floor, Vec2::Y, 1.0 / 60.0);
            let tip = bone.support.points()
                .map(|arm| Vec2::from_angle(bone.angle).rotate(arm).y)
                .fold(0.0, f32::max);
            assert!(bone.pos.y + tip + bone.radius < 150.4);
        }
        assert!(bone.is_resting(), "position={:?}, angle={}, velocity={:?}, spin={}",
            bone.pos, bone.angle, bone.velocity, bone.angular_speed);
        assert!(bone.pos.y > 144.0);
        let before = bone.pos;
        for _ in 0..18 {
            bone.step(&room(Vec::new()), Vec2::Y, 1.0 / 60.0);
        }
        assert!(!bone.is_resting());
        assert!(bone.pos.y > before.y + 0.5);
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
