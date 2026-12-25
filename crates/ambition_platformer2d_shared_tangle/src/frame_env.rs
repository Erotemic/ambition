//! Per-body movement-frame resolution.
//!
//! [`FrameResolveSet`] publishes one [`ResolvedMotionFrame`] per integrated body
//! after environmental contributions are known and before frame-relative input,
//! movement, combat, and support consumers run. [`FrameEnv::resolve`] is the
//! composition rule for localized gravity and non-orienting world acceleration.
//! The resolved frame is transient derived state and is recomputed after restore.

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use ambition_platformer2d_core::{AabbExt, AccelerationFrame, BodyKinematics, MotionFrame};

use crate::gravity::GravityCtx;

/// Environment-resolved movement frame for the current simulation tick.
/// Published only by [`FrameResolveSet`]; newly spawned bodies use the default
/// until the next resolution pass.
///
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct ResolvedMotionFrame {
    frame: MotionFrame,
}

impl Default for ResolvedMotionFrame {
    fn default() -> Self {
        Self {
            frame: MotionFrame::from_direction(
                ambition_platformer2d_core::DEFAULT_GRAVITY_DIR,
                0.0,
            ),
        }
    }
}

impl ResolvedMotionFrame {
    /// The resolved frame value. This is what crosses the kernel boundary as
    /// `MotionStepContext::frame` and what every input/combat/ability consumer
    /// interprets its body-relative quantities in.
    pub fn get(&self) -> MotionFrame {
        self.frame
    }

    /// Convenience: the frame's toward-feet direction in world space.
    pub fn down(&self) -> Vec2 {
        self.frame.down()
    }

    /// Convenience: the frame's reference basis.
    pub fn basis(&self) -> AccelerationFrame {
        self.frame.basis()
    }

    /// Publish this tick's resolved frame. Only the frame-resolution phase may
    /// call this; workspace policy guards this named mutation seam.
    pub fn publish_resolved_frame(&mut self, frame: MotionFrame) {
        self.frame = frame;
    }
}

/// The sideways motion a body has from its support: the train it stands on, or
/// the train it jumped from. What the body lets go of or fires starts with it.
/// Zero in a game without `keeps_support_motion`.
#[derive(bevy::ecs::system::SystemParam)]
pub struct SupportMotion<'w, 's> {
    bodies: Query<'w, 's, (&'static ambition_platformer2d_core::BodyFlightState, &'static ResolvedMotionFrame)>,
}

impl SupportMotion<'_, '_> {
    /// All of it (px/s).
    pub fn of(&self, body: Entity) -> Vec2 {
        self.bodies.get(body).map_or(Vec2::ZERO, |(flight, frame)| frame.get().side() * (flight.support_run + flight.frame_run))
    }

    /// The part that is already in the body's velocity (px/s): a body that
    /// stands has none there.
    pub fn in_velocity(&self, body: Entity) -> Vec2 {
        self.bodies.get(body).map_or(Vec2::ZERO, |(flight, frame)| frame.get().side() * flight.frame_run)
    }
}

/// Acceleration carried with a body's material, in its current world chart.
/// Portal transfer maps this vector. World gravity and force zones stay separate.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct CarriedAcceleration(pub Vec2);

/// The down that a body keeps, whatever pulls where it is. A game gives it to a
/// body where the room has no down of its own (open space): the body keeps its
/// last down there until the game lets the next pull turn it. Rollback state: it
/// is what happened to the body, and not a fact of where it is.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct KeptDown(pub Vec2);

/// An authored region contributing world-space acceleration WITHOUT defining
/// orientation — wind, conveyor updrafts, tractor fields. A body overlapping the
/// region accumulates `accel` on top of its gravity contribution; its reference
/// basis still comes from the gravity environment alone. This is the
/// counterexample that keeps basis and acceleration independent: lateral force
/// never rotates a body's frame, and a zero-gravity body inside a force zone
/// still knows which way its feet point.
/// Its bounds, acceleration and lifetime are rollback state.
#[derive(Component, Clone, Copy, Debug)]
pub struct ForceZone {
    /// World-space region (engine coords) the force covers.
    pub aabb: ambition_platformer2d_core::Aabb,
    /// World-space acceleration (px/s²) applied to overlapping bodies. NOT
    /// scaled by the body's gravity response — gravity response scales gravity.
    pub accel: Vec2,
}

/// Per-tick snapshot of every [`ForceZone`], mirroring
/// [`GravityZones`](crate::gravity::GravityZones) so the resolution phase reads
/// one resource. Rebuilt by [`collect_force_zones`] in the zone-snapshot phase.
#[derive(Resource, Default, Clone, Debug)]
pub struct ForceZones {
    /// `(region, acceleration, live room)`: a force zone acts only on the
    /// bodies of its own live room, by the rule gravity zones use
    /// ([`crate::gravity::zone_acts_in`]).
    zones: Vec<(
        ambition_platformer2d_core::Aabb,
        Vec2,
        Option<crate::lifecycle::LiveRoomInstance>,
    )>,
}

impl ForceZones {
    /// Sum of the world-space acceleration contributions grabbing `body`, a
    /// body of live room `room` (the same body-overlap rule gravity zones use).
    pub fn accel_for(
        &self,
        room: Option<crate::lifecycle::LiveRoomInstance>,
        body: ambition_platformer2d_core::Aabb,
    ) -> Vec2 {
        self.zones
            .iter()
            .filter(|(aabb, _, zone_room)| {
                crate::gravity::zone_acts_in(*zone_room, room) && body.strict_intersects(*aabb)
            })
            .map(|(_, accel, _)| *accel)
            .sum()
    }
}

/// Run condition of [`collect_force_zones`]: a force zone stands, or the
/// snapshot still holds one to clear.
pub fn force_zones_or_their_snapshot(zones: Query<(), With<ForceZone>>, snapshot: Res<ForceZones>) -> bool {
    !zones.is_empty() || !snapshot.zones.is_empty()
}

/// Rebuild the [`ForceZones`] snapshot from live components. Scheduled with the
/// gravity-zone snapshot, before the frame resolution phase.
pub fn collect_force_zones(
    mut snapshot: ResMut<ForceZones>,
    live: crate::lifecycle::LiveRooms,
    zones: Query<(Entity, &ForceZone)>,
) {
    snapshot.zones.clear();
    snapshot
        .zones
        .extend(zones.iter().map(|(entity, z)| (z.aabb, z.accel, live.of(entity))));
    // Entity order can change on restore. Keep one order for force addition.
    snapshot.zones.sort_unstable_by(|a, b| {
        a.1.x.total_cmp(&b.1.x).then_with(|| a.1.y.total_cmp(&b.1.y))
    });
}

/// The frame resolution phase: publishes every integrated body's
/// [`ResolvedMotionFrame`] for the tick. Configured after the environment's
/// zone snapshot and before `Platformer2dSimulationPhase::CoreSimulation`, so controller
/// interpretation, brains, combat, and integration all read this tick's value.
#[derive(SystemSet, Debug, Hash, PartialEq, Eq, Clone, Copy)]
pub struct FrameResolveSet;

/// The complete frame environment: gravity (orientation + gravity acceleration)
/// plus non-orienting force contributions. This is the resolver's ONLY input
/// bundle; nothing else composes a body frame.
#[derive(SystemParam)]
pub struct FrameEnv<'w, 's> {
    pub gravity: GravityCtx<'w, 's>,
    pub forces: Option<Res<'w, ForceZones>>,
}

impl FrameEnv<'_, '_> {
    /// Resolve the control basis at a physical body pose.
    pub fn reference_basis(&self, body: ambition_platformer2d_core::Aabb,
        room: Option<crate::lifecycle::LiveRoomInstance>) -> AccelerationFrame {
        AccelerationFrame::new(self.gravity.dir_for(room, body))
    }

    /// Resolve one body's frame: THE composition rule.
    ///
    /// - The reference basis comes from the localized gravity direction the
    ///   body's AABB overlaps (zone-or-ambient). Orientation is defined even
    ///   when the resulting acceleration is zero.
    /// - The gravity contribution is that direction scaled by the body's
    ///   authored `gravity_response` (tuning gravity × surface scale; an aerial
    ///   body's 0 keeps orientation with zero gravity acceleration).
    /// - Force-zone contributions accumulate in world space, unscaled by the
    ///   gravity response and without rotating the basis.
    pub fn resolve(
        &self,
        body: ambition_platformer2d_core::Aabb,
        room: Option<crate::lifecycle::LiveRoomInstance>,
        gravity_response: f32,
        carried: CarriedAcceleration,
    ) -> MotionFrame {
        let (basis, external) = self.environment_at(body, room);
        compose_frame(basis, external, gravity_response, carried)
    }

    fn environment_at(
        &self,
        body: ambition_platformer2d_core::Aabb,
        room: Option<crate::lifecycle::LiveRoomInstance>,
    ) -> (AccelerationFrame, Vec2) {
        let basis = self.reference_basis(body, room);
        let external = self.forces.as_deref().map_or(Vec2::ZERO, |forces| forces.accel_for(room, body));
        (basis, external)
    }

    /// The frame of a body whose canonical gravity response
    /// (authored gravity × its response factor) is `canonical_response`: the
    /// response converts to the body's scale
    /// ([`BodyMaterial::gravity_response`]) and nothing else does. A response
    /// that cannot be derived gives the refused frame
    /// ([`MotionFrame::with_refused_response`]), which the movement kernel
    /// will not step. Resolve the room only if the environment varies by location.
    ///
    /// [`BodyMaterial::gravity_response`]: ambition_platformer2d_core::frame::BodyMaterial::gravity_response
    pub fn resolve_body(
        &self,
        body: &BodyKinematics,
        room: impl FnOnce() -> Option<crate::lifecycle::LiveRoomInstance>,
        canonical_response: f32,
        carried: CarriedAcceleration,
        kept: Option<&KeptDown>,
    ) -> MotionFrame {
        let uniform = self.gravity.uniform_direction()
            .filter(|_| self.forces.as_deref().is_none_or(|forces| forces.zones.is_empty()));
        let (basis, external) = match uniform {
            Some(down) => (AccelerationFrame::new(down), Vec2::ZERO),
            None => self.environment_at(body.aabb(), room()),
        };
        let basis = kept.map_or(basis, |kept| AccelerationFrame::new(kept.0));
        match body.material.gravity_response(canonical_response) {
            Ok(response) => compose_frame(basis, external, response, carried),
            Err(_) => compose_frame(basis, external, 0.0, carried).with_refused_response(),
        }
    }
}

fn compose_frame(
    basis: AccelerationFrame,
    external: Vec2,
    gravity_response: f32,
    carried: CarriedAcceleration,
) -> MotionFrame {
    MotionFrame::with_accelerations(basis, basis.down * gravity_response.max(0.0), external)
        .with_carried_acceleration(carried.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gravity::{BaseGravity, GravityZone, GravityZones};
    use ambition_platformer2d_core::Aabb;

    fn env_app() -> App {
        let mut app = App::new();
        app.init_resource::<crate::gravity::GravityField>();
        app.init_resource::<BaseGravity>();
        app.init_resource::<GravityZones>();
        app.init_resource::<ForceZones>();
        app.add_systems(
            Update,
            (crate::gravity::collect_gravity_zones, collect_force_zones),
        );
        app
    }

    fn resolve_in(app: &mut App, body: Aabb, response: f32) -> MotionFrame {
        let mut state: bevy::ecs::system::SystemState<FrameEnv> =
            bevy::ecs::system::SystemState::new(app.world_mut());
        let env = state.get(app.world()).expect("frame env params");
        env.resolve(body, None, response, CarriedAcceleration::default())
    }

    /// OW1: two live rooms, and a gravity zone and a force zone stamped into
    /// the first. A body of the first room in their region is turned and
    /// pushed; a body of the second room at the same place stands under the
    /// ambient with no push.
    #[test]
    fn carried_acceleration_has_one_snapshot_value_and_does_not_turn_the_frame() {
        use ambition_platformer2d_core::snapshot::{encode_state, decode_state};
        let carried = CarriedAcceleration(Vec2::new(-140.0, 65.0));
        assert_eq!(decode_state::<CarriedAcceleration>(&encode_state(&carried)), Some(carried));
        let mut app = env_app();
        app.update();
        let mut state: bevy::ecs::system::SystemState<FrameEnv> =
            bevy::ecs::system::SystemState::new(app.world_mut());
        let env = state.get(app.world()).unwrap();
        let frame = env.resolve(Aabb::new(Vec2::ZERO, Vec2::splat(8.0)), None, 900.0, carried);
        assert_eq!(frame.down(), Vec2::Y);
        assert_eq!(frame.gravity_acceleration(), Vec2::Y * 900.0);
        assert_eq!(frame.external_acceleration(), carried.0);
        let invalid = encode_state(&CarriedAcceleration(Vec2::splat(f32::INFINITY)));
        assert!(decode_state::<CarriedAcceleration>(&invalid).is_none());
    }

    #[test]
    fn a_zone_acts_only_on_the_bodies_of_its_own_live_room() {
        use crate::lifecycle::{InRoomInstance, LiveRoomInstance, RoomInstanceRoot};
        let mut app = env_app();
        let first = LiveRoomInstance::ACTIVATION;
        let second = first.next();
        for room in [first, second] {
            app.world_mut().spawn((RoomInstanceRoot, room));
        }
        let region = Aabb::new(Vec2::new(100.0, 0.0), Vec2::new(50.0, 50.0));
        app.world_mut().spawn((
            GravityZone { aabb: region, dir: Vec2::new(-1.0, 0.0) },
            InRoomInstance(first),
        ));
        app.world_mut().spawn((
            ForceZone { aabb: region, accel: Vec2::new(0.0, -300.0) },
            InRoomInstance(first),
        ));
        app.update();
        let body = Aabb::new(Vec2::new(100.0, 0.0), Vec2::new(10.0, 10.0));
        let resolve = |app: &mut App, room| {
            let mut state: bevy::ecs::system::SystemState<FrameEnv> =
                bevy::ecs::system::SystemState::new(app.world_mut());
            let env = state.get(app.world()).expect("frame env params");
            let frame = env.resolve(body, room, 900.0, CarriedAcceleration::default());
            (frame.down(), frame.external_acceleration())
        };
        assert_eq!(
            resolve(&mut app, Some(first)),
            (Vec2::new(-1.0, 0.0), Vec2::new(0.0, -300.0)),
            "a body of the zones' own room"
        );
        assert_eq!(
            resolve(&mut app, Some(second)),
            (Vec2::new(0.0, 1.0), Vec2::ZERO),
            "a body of the other live room at the same place"
        );
    }

    #[test]
    fn basis_comes_from_gravity_orientation_even_at_zero_response() {
        let mut app = env_app();
        app.world_mut().spawn(GravityZone {
            aabb: Aabb::new(Vec2::new(100.0, 0.0), Vec2::new(50.0, 50.0)),
            dir: Vec2::new(-1.0, 0.0), // left
        });
        app.update();
        let body = Aabb::new(Vec2::new(100.0, 0.0), Vec2::new(10.0, 10.0));
        let frame = resolve_in(&mut app, body, 0.0);
        assert_eq!(frame.down(), Vec2::new(-1.0, 0.0), "orientation retained");
        assert_eq!(frame.acceleration(), Vec2::ZERO, "zero response, zero pull");
    }

    #[test]
    fn force_zone_accumulates_without_rotating_the_basis() {
        let mut app = env_app();
        app.world_mut().spawn(ForceZone {
            aabb: Aabb::new(Vec2::new(0.0, 0.0), Vec2::new(50.0, 50.0)),
            accel: Vec2::new(300.0, 0.0), // lateral wind
        });
        app.update();
        let body = Aabb::new(Vec2::new(0.0, 0.0), Vec2::new(10.0, 10.0));
        let frame = resolve_in(&mut app, body, 900.0);
        assert_eq!(frame.down(), Vec2::new(0.0, 1.0), "wind does not rotate");
        assert_eq!(frame.gravity_acceleration(), Vec2::new(0.0, 900.0));
        assert_eq!(frame.external_acceleration(), Vec2::new(300.0, 0.0));
        assert_eq!(
            frame.acceleration(),
            Vec2::new(300.0, 900.0),
            "gravity and wind contributions compose in world space"
        );
    }

    #[test]
    fn multiple_contributions_compose_and_gravity_response_scales_only_gravity() {
        let mut app = env_app();
        app.world_mut().spawn(ForceZone {
            aabb: Aabb::new(Vec2::ZERO, Vec2::new(50.0, 50.0)),
            accel: Vec2::new(200.0, 0.0),
        });
        app.world_mut().spawn(ForceZone {
            aabb: Aabb::new(Vec2::ZERO, Vec2::new(50.0, 50.0)),
            accel: Vec2::new(0.0, -100.0),
        });
        app.update();
        let body = Aabb::new(Vec2::ZERO, Vec2::new(10.0, 10.0));
        // Zero gravity response: force zones still reach the body, unscaled.
        let frame = resolve_in(&mut app, body, 0.0);
        assert_eq!(frame.gravity_acceleration(), Vec2::ZERO);
        assert_eq!(frame.external_acceleration(), Vec2::new(200.0, -100.0));
        assert_eq!(frame.acceleration(), Vec2::new(200.0, -100.0));
        assert_eq!(frame.down(), Vec2::new(0.0, 1.0));
    }

    #[test]
    fn overlapping_force_zones_do_not_depend_on_spawn_order() {
        let forces = [
            Vec2::new(100_000_000.0, -100_000_000.0),
            Vec2::new(-100_000_000.0, 100_000_000.0),
            Vec2::new(1.0, 2.0),
        ];
        let resolve = |order: [usize; 3]| {
            let mut app = env_app();
            let region = Aabb::new(Vec2::ZERO, Vec2::splat(50.0));
            for index in order {
                app.world_mut().spawn(ForceZone {
                    aabb: region,
                    accel: forces[index],
                });
            }
            app.update();
            resolve_in(&mut app, Aabb::new(Vec2::ZERO, Vec2::splat(10.0)), 0.0)
                .external_acceleration()
        };
        let expected = resolve([0, 1, 2]);
        for order in [[0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]] {
            assert_eq!(resolve(order), expected, "force-zone spawn order {order:?}");
        }
    }

    #[test]
    fn zone_selection_uses_body_overlap_not_center_point() {
        let mut app = env_app();
        app.world_mut().spawn(GravityZone {
            aabb: Aabb::new(Vec2::new(100.0, 0.0), Vec2::new(20.0, 20.0)),
            dir: Vec2::new(0.0, -1.0),
        });
        app.update();
        // Body center OUTSIDE the zone but its AABB overlaps it: grabbed.
        let straddling = Aabb::new(Vec2::new(70.0, 0.0), Vec2::new(15.0, 15.0));
        let frame = resolve_in(&mut app, straddling, 900.0);
        assert_eq!(
            frame.down(),
            Vec2::new(0.0, -1.0),
            "a zone grabs a body the body TOUCHES"
        );
    }
}
