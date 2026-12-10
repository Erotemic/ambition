//! Motion and optional Avian2D contacts for cosmetic debris.
//! The platformer simulation owns gameplay collision.

#[cfg(any(feature = "secondary_motion", feature = "physics_debris"))]
pub mod recipe;
#[cfg(feature = "physics_debris")]
mod rigid;
#[cfg(feature = "secondary_motion")]
pub mod partition;
#[cfg(feature = "secondary_motion")]
pub mod motion;

#[cfg(feature = "physics_debris")]
use bevy::color::Alpha;

#[cfg(feature = "physics_debris")]
use ambition_platformer2d_shared_tangle::lifecycle::AnimatedWorldSpriteTint;
#[cfg(feature = "physics_debris")]
use avian2d::prelude::*;
#[cfg(feature = "physics_debris")]
use bevy::math::Vec2 as BVec2;
#[cfg(feature = "physics_debris")]
use ambition_platformer2d_shared_tangle::physics::PhysicsSandboxSettings;
use bevy::prelude::*;


#[cfg(feature = "physics_debris")]
const SANDBOX_GRAVITY: f32 = 1250.0;
#[cfg(feature = "physics_debris")]
const PHYSICS_DESPAWN_GRACE: f32 = 0.25;
#[cfg(feature = "physics_debris")]
const FLOOR_LAYER: u32 = 1;
#[cfg(feature = "physics_debris")]
const PIECE_LAYER: u32 = 2;

/// A room-owned Avian entity. Its room's retirement does not despawn it: it
/// is [`RetiredByOwner`], and this crate disables it, lets the solver drop it
/// and then despawns it ([`retire_physics_entity`]).
///
/// [`RetiredByOwner`]: ambition_platformer2d_shared_tangle::lifecycle::RetiredByOwner
#[derive(Component, Clone, Copy, Debug)]
#[require(ambition_platformer2d_shared_tangle::lifecycle::RetiredByOwner)]
pub struct PhysicsRoomEntity;

/// A body that has been disabled and hidden, but not yet despawned.
#[cfg(feature = "physics_debris")]
#[derive(Component, Clone, Copy, Debug)]
pub struct PendingPhysicsDespawn {
    pub timer: f32,
}

/// The compound collider for one live room's supported floor and walls.
#[cfg(feature = "physics_debris")]
#[derive(Component, Clone, Copy, Debug)]
pub struct PhysicsRoomFloor;

/// A test or profiler body without a fracture plan.
#[cfg(feature = "physics_debris")]
#[derive(Component, Clone, Copy, Debug)]
#[require(AnimatedWorldSpriteTint)]
pub struct PhysicsDebris {
    pub lifetime: f32,
}

/// Two colliders meet only when they are in one live room.
///
/// Avian has one space, and the live rooms are placed in it by their own
/// geometry, so two live rooms overlap there. Without this, debris of Bob's
/// room bounced on debris of Alice's room at the same position. A collider
/// with no room stamp can meet other unscoped colliders in a stand-alone test.
#[cfg(feature = "physics_debris")]
#[derive(bevy::ecs::system::SystemParam)]
pub struct OneRoomContacts<'w, 's> {
    stamps: Query<'w, 's, &'static ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>,
}

#[cfg(feature = "physics_debris")]
impl avian2d::collision::hooks::CollisionHooks for OneRoomContacts<'_, '_> {
    fn filter_pairs(&self, collider1: Entity, collider2: Entity, _commands: &mut Commands) -> bool {
        match (self.stamps.get(collider1), self.stamps.get(collider2)) {
            (Ok(first), Ok(second)) => first.0 == second.0,
            (Err(_), Err(_)) => true,
            _ => false,
        }
    }
}

/// Pause avian while nothing it owns exists, and unpause the moment something does.
///
/// The predicate is debris presence: debris is the only dynamic population
/// avian has here, so "no debris" means "nothing for the solver to solve". A
/// room's floor (`PhysicsRoomFloor`) is a static body and does not count.
/// Ambition's own
/// bodies are not avian bodies — they live in `GgrsSchedule` and never appear in
/// this query.
#[cfg(feature = "physics_debris")]
fn pause_physics_when_no_debris_exists(
    // Debris only: a room's floor is a static body that stays for the life
    // of its room, and it has nothing to solve without debris on it. A
    // retired piece is disabled and waits only for its despawn, which runs in
    // `Update` while avian is paused.
    debris: Query<(), (Or<(With<PhysicsDebris>, With<rigid::RigidPiece>)>, Without<PendingPhysicsDespawn>)>,
    mut physics_time: ResMut<Time<avian2d::schedule::Physics>>,
) {
    use avian2d::schedule::PhysicsTime as _;
    let wanted = debris.iter().next().is_some();
    if wanted == physics_time.is_paused() {
        // ⛔ Only on a CHANGE. `ResMut` marks its resource changed on DEREF, so
        // touching it every frame would announce a change that did not happen to
        // every reader — the exact defect fixed in the hot-reload watcher.
        if wanted {
            physics_time.unpause();
        } else {
            physics_time.pause();
        }
    }
}

/// Avian steps: it is not paused.
#[cfg(feature = "physics_debris")]
fn physics_is_running(physics_time: Res<Time<avian2d::schedule::Physics>>) -> bool {
    use avian2d::schedule::PhysicsTime as _;
    !physics_time.is_paused()
}

#[cfg(feature = "physics_debris")]
pub struct AmbitionPhysicsPlugin;

#[cfg(feature = "physics_debris")]
impl Plugin for AmbitionPhysicsPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(retire_physics_entities_of_retired_rooms);
        app.init_resource::<PhysicsSandboxSettings>()
            .insert_resource(Gravity(BVec2::new(0.0, -SANDBOX_GRAVITY)))
            // No body here is interpolated (avian's default interpolates none),
            // so its interpolation plugin ran 19 systems a frame for no entity.
            .add_plugins(
                PhysicsPlugins::default()
                    .with_collision_hooks::<OneRoomContacts>()
                    .build()
                    .disable::<avian2d::interpolation::PhysicsInterpolationPlugin>(),
            )
            // The trees avian optimizes each step hold the debris, a few dozen
            // pieces. Its default clones the tree into an async task and then
            // waits on it; on the serial executor that wait was ~0.6 ms a frame
            // while debris lived (hub, Mary-O route), more than the work. In
            // place on this thread is safe: nothing here asks a spatial query
            // during the step (the one hook filters pairs by room stamp).
            .insert_resource(avian2d::collider_tree::ColliderTreeOptimization {
                optimize_in_place: true,
                use_async_tasks: false,
                ..Default::default()
            })
            // ⛔⛔ AVIAN REGISTERS THESE IN `Plugin::finish`, AND `App::update()`
            // NEVER CALLS `finish()` — only `App::run()` does. So every
            // composition driven by an update loop (the whole test suite, the
            // no-window render recipe, the headless hosts) reaches avian's
            // systems with the diagnostics resources ABSENT, and a system taking
            // `ResMut<...Diagnostics>` fails param validation with "Resource does
            // not exist" — which Bevy 0.19 turns into a panic that unwinds the
            // whole fixed-main schedule. Explicit init is idempotent and is the
            // only thing standing between that and a dozen unrelated red tests.
            //
            // ⚠ THIS LIST GOES STALE ON AN AVIAN BUMP. avian 0.7 added a fourth
            // (`ColliderTreeDiagnostics`, for the new collider-tree broad phase)
            // and the symptom was twelve app tests failing inside
            // `update_moved_collider_aabbs`, none of which is about physics. If
            // an avian upgrade reddens tests with that message, the fix is
            // another line here: grep avian for `register_physics_diagnostics`.
            .init_resource::<avian2d::collision::CollisionDiagnostics>()
            .init_resource::<avian2d::dynamics::solver::SolverDiagnostics>()
            .init_resource::<avian2d::spatial_query::SpatialQueryDiagnostics>()
            .init_resource::<avian2d::collider_tree::ColliderTreeDiagnostics>()
            // Avian propagates every entity's transform before each fixed
            // step so that its bodies start from current transforms. While
            // it is paused it steps nothing, so the propagation is for no
            // reader. MEASURED (hub `basement_enemies`, profiling build with
            // the probe): ~0.4 ms a frame, debris or not. The pause below
            // clears in `Update`, so the first fixed step after debris
            // appears propagates again before avian steps.
            .configure_sets(
                FixedPostUpdate,
                avian2d::physics_transform::PhysicsTransformSystems::Propagate.run_if(physics_is_running),
            )
            .add_systems(
                Update,
                (
                    // Each while it has a piece to age or to retire.
                    update_physics_debris_lifetimes.run_if(any_with_component::<PhysicsDebris>),
                    complete_pending_physics_despawns.run_if(any_with_component::<PendingPhysicsDespawn>),
                    // ⭐⭐ PAUSE AVIAN WHILE THERE IS NO DEBRIS. This plugin is
                    // gated on a feature literally called `physics_debris`, and
                    // it installs `PhysicsPlugins::default()` — the WHOLE of
                    // avian2d. Tracy on a Smash match, 2026-08-29, found its
                    // schedules running every fixed step with no debris in the
                    // world at all: `PhysicsSchedule` plus ~6.4 `SubstepSchedule`
                    // steps per frame, while Ambition's own collision runs
                    // separately in `GgrsSchedule`.
                    //
                    // ⚠ SIZED BEFORE IT WAS WRITTEN: ~40–60us/frame after the
                    // measured 2.4x Tracy inflation, about 1% and BELOW this
                    // machine's noise floor. ⛔ NO frame-time claim is made. It
                    // is here because it is the brief's invariant stated
                    // exactly — *a capability installed but dormant should cost
                    // very little* — and a cosmetic effect paying for a physics
                    // engine is that invariant broken.
                    //
                    // ⭐ PAUSE, NOT A SCHEDULE GATE, on purpose: pausing is
                    // avian's own supported API (`PhysicsTime::pause`), so its
                    // schedules still run their bookkeeping and a body spawned
                    // this frame is initialised normally — it simply does not
                    // step. Skipping the schedules outright would be reaching
                    // past the library's contract to save the same microseconds.
                    pause_physics_when_no_debris_exists,
                )
                    .chain(),
            );
        rigid::install(app);
    }
}

#[cfg(feature = "physics_debris")]
pub fn update_physics_debris_lifetimes(
    mut commands: Commands,
    time: Res<Time>,
    settings: Res<PhysicsSandboxSettings>,
    mut query: Query<(Entity, &mut PhysicsDebris, Option<&mut Sprite>, Has<Sleeping>), Without<PendingPhysicsDespawn>>,
) {
    let dt = time.delta_secs();
    for (entity, mut debris, sprite, sleeping) in &mut query {
        if !settings.debris_enabled {
            retire_physics_entity(&mut commands, entity);
            continue;
        }
        debris.lifetime = debris.lifetime.min(settings.default_lifetime.max(0.1));
        debris.lifetime -= dt;
        if sleeping {
            debris.lifetime = debris.lifetime.min(0.38);
        }
        if debris.lifetime <= 0.0 {
            retire_physics_entity(&mut commands, entity);
        } else if let Some(mut sprite) = sprite {
            let fade = (debris.lifetime / 0.32).min(1.0);
            if sprite.color.alpha() > fade {
                sprite.color.set_alpha(fade);
            }
        }
    }
}

#[cfg(feature = "physics_debris")]
pub fn complete_pending_physics_despawns(
    mut commands: Commands,
    time: Res<Time>,
    mut query: Query<(Entity, &mut PendingPhysicsDespawn)>,
) {
    let dt = time.delta_secs();
    for (entity, mut pending) in &mut query {
        pending.timer -= dt;
        if pending.timer <= 0.0 {
            commands.entity(entity).despawn();
        }
    }
}

/// Take down the physics entities whose room retired.
#[cfg(feature = "physics_debris")]
fn retire_physics_entities_of_retired_rooms(
    retired: On<Add, ambition_platformer2d_shared_tangle::lifecycle::RoomRetired>,
    physics: Query<(), With<PhysicsRoomEntity>>,
    mut commands: Commands,
) {
    if physics.contains(retired.entity) {
        retire_physics_entity(&mut commands, retired.entity);
    }
}

/// Tear down an Avian-managed entity safely: disabled and hidden now,
/// despawned after the solver has dropped it.
#[cfg(feature = "physics_debris")]
pub(crate) fn retire_physics_entity(commands: &mut Commands, entity: Entity) {
    // Disabling the physics of a body that no longer exists is the outcome this wants.
    commands.entity(entity).try_insert((
        RigidBodyDisabled,
        ColliderDisabled,
        PendingPhysicsDespawn {
            timer: PHYSICS_DESPAWN_GRACE,
        },
        Visibility::Hidden,
    ));
}

/// Without Avian there is no rigid body to take down: the pieces' own motion
/// calls this for a partner body it never has.
#[cfg(all(feature = "secondary_motion", not(feature = "physics_debris")))]
pub(crate) fn retire_physics_entity(_commands: &mut Commands, _entity: Entity) {}

#[cfg(test)]
mod tests {
    #[cfg(feature = "physics_debris")]
    use super::*;
    use ambition_platformer2d_shared_tangle::physics::PhysicsSandboxSettings;

    #[test]
    fn physics_sandbox_settings_defaults_are_sensible() {
        let s = PhysicsSandboxSettings::default();
        assert!(s.debris_enabled, "debris should default on for the sandbox");
        assert!(
            s.static_room_colliders,
            "room colliders should default on so debris bounces off geometry"
        );
        assert!(
            s.default_lifetime > 0.0,
            "debris lifetime must be positive: got {}",
            s.default_lifetime
        );
        assert!(
            s.default_lifetime < 60.0,
            "debris lifetime should be a few seconds, not minutes"
        );
    }

    /// Each debris burst is thrown in the live room its message names. Two
    /// live rooms have geometry of two heights, and one burst is asked for in
    /// each at one position. Each piece carries the stamp of its own room and
    /// is placed by the geometry of that room. A third burst names no room,
    /// and it is dropped while two rooms are live. When the reader took the
    /// sole live room's geometry, it did not run while two rooms were live.
    ///
    /// Two debris pieces overlap at one position, with no gravity. In one
    /// live room they collide and are pushed apart (the control); in two live
    /// rooms they do not meet and stay where they are. Avian has one space,
    /// and two live rooms overlap in it.
    ///
    /// ⚠ Built only with the `physics_debris` feature, as the hook is.
    #[cfg(feature = "physics_debris")]
    #[test]
    fn debris_of_two_live_rooms_does_not_meet() {
        use ambition_platformer2d_shared_tangle::lifecycle::{InRoomInstance, LiveRoomInstance};
        let apart_after = |second_room: LiveRoomInstance| -> f32 {
            let mut app = App::new();
            app.add_plugins((
                bevy::MinimalPlugins,
                bevy::transform::TransformPlugin,
                bevy::asset::AssetPlugin::default(),
                bevy::mesh::MeshPlugin,
                AmbitionPhysicsPlugin,
            ));
            app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                std::time::Duration::from_millis(16),
            ));
            app.insert_resource(Gravity(BVec2::ZERO));
            app.finish();
            app.cleanup();
            let piece = |room: LiveRoomInstance, x: f32| {
                (
                    Transform::from_xyz(x, 0.0, 0.0),
                    RigidBody::Dynamic,
                    Collider::rectangle(8.0, 8.0),
                    ActiveCollisionHooks::FILTER_PAIRS,
                    InRoomInstance(room),
                    // Debris, as production's pieces are: avian runs only
                    // while debris exists.
                    PhysicsDebris { lifetime: 10.0 },
                )
            };
            let first = app.world_mut().spawn(piece(LiveRoomInstance::ACTIVATION, 0.0)).id();
            let second = app.world_mut().spawn(piece(second_room, 1.0)).id();
            for _ in 0..30 {
                app.update();
            }
            let at = |entity| app.world().get::<Transform>(entity).expect("a debris piece").translation.x;
            (at(second) - at(first)).abs()
        };
        let one_room = apart_after(LiveRoomInstance::ACTIVATION);
        let two_rooms = apart_after(LiveRoomInstance::ACTIVATION.next());
        assert!(
            one_room > 2.0 && (two_rooms - 1.0).abs() < 1e-3,
            "(the pieces' distance after 30 steps in one live room, in two live rooms) = \
             ({one_room}, {two_rooms}); in one room they push apart, in two they stay 1.0 apart"
        );
    }

    /// While avian is paused, its transform propagation before each fixed
    /// step does not run; debris wakes it.
    ///
    /// ⚠ Built only with the `physics_debris` feature, as the plugin is.
    #[cfg(feature = "physics_debris")]
    #[test]
    fn the_propagation_before_physics_sleeps_while_avian_is_paused() {
        #[derive(Resource, Default)]
        struct Runs(u32);
        let mut app = App::new();
        app.add_plugins((
            bevy::MinimalPlugins,
            bevy::transform::TransformPlugin,
            bevy::asset::AssetPlugin::default(),
            bevy::mesh::MeshPlugin,
            AmbitionPhysicsPlugin,
        ));
        // One fixed step for each update.
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            std::time::Duration::from_secs_f64(1.0 / 64.0),
        ));
        app.init_resource::<Runs>();
        app.add_systems(
            FixedPostUpdate,
            (|mut runs: ResMut<Runs>| runs.0 += 1)
                .in_set(avian2d::physics_transform::PhysicsTransformSystems::Propagate),
        );
        app.finish();
        app.cleanup();
        for _ in 0..10 {
            app.update();
        }
        assert_eq!(app.world().resource::<Runs>().0, 0, "the propagation ran while avian was paused");

        app.world_mut().spawn((PhysicsDebris { lifetime: 10.0 }, Transform::default()));
        for _ in 0..10 {
            app.update();
        }
        assert!(app.world().resource::<Runs>().0 > 0, "debris did not wake the propagation");

        // The ageing and retiring passes run while there is a piece: a piece
        // that outlives its lifetime is retired, then despawned.
        let short = app.world_mut().spawn((PhysicsDebris { lifetime: 0.05 }, Transform::default())).id();
        for _ in 0..((PHYSICS_DESPAWN_GRACE * 64.0) as usize + 16) {
            app.update();
        }
        assert!(app.world().get_entity(short).is_err(), "an expired piece was never despawned");
    }

    /// Avian optimizes its debris trees in place on this thread, not in an
    /// async task the step then waits on (~0.6 ms a frame, hub Mary-O route).
    /// Checked after the plugins finish and a step with debris, so a default
    /// put back by avian's own plugin would show.
    #[cfg(feature = "physics_debris")]
    #[test]
    fn avian_optimizes_its_trees_in_place_on_this_thread() {
        let mut app = App::new();
        app.add_plugins((
            bevy::MinimalPlugins,
            bevy::transform::TransformPlugin,
            bevy::asset::AssetPlugin::default(),
            bevy::mesh::MeshPlugin,
            AmbitionPhysicsPlugin,
        ));
        app.finish();
        app.cleanup();
        app.world_mut().spawn((PhysicsDebris { lifetime: 10.0 }, Transform::default()));
        for _ in 0..3 {
            app.update();
        }
        let settings = app.world().resource::<avian2d::collider_tree::ColliderTreeOptimization>();
        assert!(
            settings.optimize_in_place && !settings.use_async_tasks,
            "avian optimizes its trees in an async task the step waits on: {settings:?}"
        );
    }

    /// Avian runs no transform-interpolation system: no body is interpolated.
    /// The control: avian's own systems are there.
    #[cfg(feature = "physics_debris")]
    #[test]
    fn avian_runs_no_interpolation_for_bodies_it_does_not_interpolate() {
        let mut app = App::new();
        app.add_plugins((
            bevy::MinimalPlugins,
            bevy::transform::TransformPlugin,
            bevy::asset::AssetPlugin::default(),
            bevy::mesh::MeshPlugin,
            AmbitionPhysicsPlugin,
        ));
        app.finish();
        app.cleanup();
        let count = |app: &App, prefix: &str| {
            app.world()
                .resource::<bevy::ecs::schedule::Schedules>()
                .iter()
                .flat_map(|(_, schedule)| schedule.graph().systems.iter().map(|(_, system, _)| system.name().to_string()).collect::<Vec<_>>())
                .filter(|name| name.starts_with(prefix))
                .count()
        };
        assert!(count(&app, "avian2d::") > 0, "control: avian's systems are installed");
        assert_eq!(count(&app, "bevy_transform_interpolation::"), 0, "avian installs transform-interpolation systems");
    }

    /// Avian pauses when the only debris left is retired: hidden, disabled,
    /// and waiting for its despawn. The control: one live piece keeps it awake.
    #[cfg(feature = "physics_debris")]
    #[test]
    fn retired_debris_does_not_keep_avian_awake() {
        use avian2d::schedule::PhysicsTime as _;
        let paused = |live: usize, retired: usize| {
            let mut app = App::new();
            app.init_resource::<Time<avian2d::schedule::Physics>>();
            app.add_systems(Update, pause_physics_when_no_debris_exists);
            for _ in 0..live {
                app.world_mut().spawn(PhysicsDebris { lifetime: 10.0 });
            }
            for _ in 0..retired {
                app.world_mut().spawn((PhysicsDebris { lifetime: 0.0 }, PendingPhysicsDespawn { timer: PHYSICS_DESPAWN_GRACE }));
            }
            app.update();
            app.world().resource::<Time<avian2d::schedule::Physics>>().is_paused()
        };
        assert!(!paused(1, 3), "control: a live piece keeps avian awake");
        assert!(paused(0, 3), "retired debris kept avian awake");
    }

    /// A room's retirement marks a physics resident instead of despawning it,
    /// and this crate takes it down. The control: a resident that is not this
    /// crate's keeps its mark and nothing else.
    #[cfg(feature = "physics_debris")]
    #[test]
    fn a_retired_rooms_physics_resident_is_taken_down_here() {
        use ambition_platformer2d_shared_tangle::lifecycle::{RetiredByOwner, RoomRetired};
        let mut app = App::new();
        app.add_observer(retire_physics_entities_of_retired_rooms);
        let physics = app.world_mut().spawn(PhysicsRoomEntity).id();
        let other = app.world_mut().spawn(RetiredByOwner).id();
        assert!(app.world().entity(physics).contains::<RetiredByOwner>());
        for entity in [physics, other] {
            app.world_mut().entity_mut(entity).insert(RoomRetired);
        }
        app.world_mut().flush();
        assert!(app.world().entity(physics).contains::<PendingPhysicsDespawn>());
        assert!(!app.world().entity(other).contains::<PendingPhysicsDespawn>());
    }
}
