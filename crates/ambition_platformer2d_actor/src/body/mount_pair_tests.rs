//! Tests for the rider/mount link: per-tick rider-to-mount snapping and the
//! mount-death dissolution that re-grounds and re-brains the rider.
//!
//! ⭐ THESE ARMS TEST `ambition_mount` FROM THE COMPOSITION. They stayed in this
//! crate when the pair was carved (D33) because their fixtures build real riders
//! through this crate's construction road — `ActorClusterSeed`,
//! `ActorDisposition`, the boss systems — which is exactly what a mount crate
//! does not have and should not grow.
use ambition_platformer2d_core::ControlButton;
use ambition_characters::actor::limb::LimbSlot;
use ambition_characters::control::DrivingParticipant;
use ambition_mount::*;
use ambition_platformer2d_core as ae;
use ambition_platformer2d_core::CenteredAabb;
use ambition_platformer2d_shared_tangle::body::MountDied;
use bevy::prelude::*;

/// A patrol lane centre no derivation would ever produce — the marker the
/// boss-rider dismount tests below check for.
const AUTHORED_BOSS_LANE_X: f32 = 4242.0;

use ambition_platformer2d_actor_spawn::body_seed::ActorClusterBundle;
use ambition_platformer2d_core::body_clusters::ActorSurfaceState;
use ambition_platformer2d_core::body_clusters::BodyKinematics;

fn hostile(sprite_content: &ambition_sprite_sheet::SpriteContent,
    id: &str,
    archetype_brain: &str,
    pos: ae::Vec2,
    size: ae::Vec2,
) -> (
    ambition_combat::components::ActorDisposition,
    ActorClusterBundle,
) {
    let aabb = ae::Aabb::new(pos, size * 0.5);
    let mut enemy = ambition_platformer2d_actor_spawn::body_seed::ActorClusterSeed::new(&sprite_content,
        id,
        id,
        aabb,
        ambition_entity_catalog::placements::CharacterBrain::Custom(archetype_brain.into()),
        &[],
    );
    enemy.kin.canonical_size = size;
    enemy.kin.pos = pos;
    enemy.health.reset();
    (
        ambition_combat::components::ActorDisposition::Hostile,
        enemy.into_components(),
    )
}

/// Read an entity's enemy kinematics/status/surface from its
/// cluster components for test assertions.
fn rider_kin(
    world: &bevy::prelude::World,
    e: bevy::prelude::Entity,
) -> ambition_platformer2d_core::BodyKinematics {
    *world
        .entity(e)
        .get::<ambition_platformer2d_core::BodyKinematics>()
        .expect("enemy entity has BodyKinematics")
}

fn rider_surface(
    world: &bevy::prelude::World,
    e: bevy::prelude::Entity,
) -> ambition_platformer2d_core::body_clusters::ActorSurfaceState {
    *world
        .entity(e)
        .get::<ambition_platformer2d_core::body_clusters::ActorSurfaceState>()
        .expect("enemy entity has ActorSurfaceState")
}

fn build_app() -> App {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    // `enforce_mount_rider_link` emits `MountDied` on dissolution; register the
    // message so its `MessageWriter` resolves in the harness (Q19).
    app.add_message::<MountDied>();
    app.add_message::<RiderDismounted>();
    app
}

/// Sync pose stands the rider on the mount's seat (its centre half its height
/// above `Mountable.seat`)
/// and zeroes the rider's velocity each tick.
#[test]
fn sync_riders_to_mounts_snaps_rider_to_mount_offset() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
    let mut app = build_app();
    app.add_systems(Update, sync_riders_to_mounts);

    let mount_pos = ae::Vec2::new(100.0, 50.0);
    let mount_size = ae::Vec2::new(126.0, 52.0);
    let mount = app
        .world_mut()
        .spawn((
            hostile(&sprite_content, "mount", "burning_flying_shark", mount_pos, mount_size),
            CenteredAabb::from_center_size(mount_pos, mount_size),
            // Seated on its top, as a creature ridden on its back is.
            Mountable::at(ae::Vec2::new(0.0, -mount_size.y * 0.5)),
            MountSlot { rider: None },
        ))
        .id();

    // Rider's authored position is something arbitrary; the sync
    // system should snap it to the mount's pos + offset on the
    // first tick.
    let rider_start = ae::Vec2::new(999.0, 999.0);
    let rider_size = ae::Vec2::new(44.0, 78.0);
    let rider = app
        .world_mut()
        .spawn((
            hostile(&sprite_content, "rider", "pirate_raider", rider_start, rider_size),
            CenteredAabb::from_center_size(rider_start, rider_size),
            RidingOn { mount },
            ambition_mount::ride_armed(),
        ))
        .id();
    // Both halves of the pair, as construction wires them: the saddle pins
    // only an active ride.
    app.world_mut().entity_mut(mount).insert(saddle_holding(rider));
    // Pre-poison rider velocity so the assertion that the sync
    // zeroes it isn't a no-op against the default.
    app.world_mut()
        .get_mut::<ambition_platformer2d_core::body_clusters::BodyKinematics>(rider)
        .unwrap()
        .vel = ae::Vec2::new(500.0, -200.0);
    app.world_mut()
        .get_mut::<ambition_platformer2d_core::body_clusters::ActorSurfaceState>(rider)
        .unwrap()
        .gravity_scale = 1.0;

    app.update();

    let k = rider_kin(app.world(), rider);
    let s = rider_surface(app.world(), rider);
    // Its soles on the seat: centre half ITS height above the mount's top.
    assert_eq!(
        k.pos,
        ae::Vec2::new(100.0, 50.0 - 26.0 - 39.0),
        "the rider stands on the seat, its soles on the mount's top",
    );
    assert_eq!(k.vel, ae::Vec2::ZERO, "rider vel zeroed by sync");
    assert_eq!(
        s.gravity_scale, 1.0,
        "the saddle wrote the rider's authored gravity scale; a held body's \
         zero pull belongs to the frame resolver, which reads `PoseOwnedExternally`"
    );

    let aabb = app.world().entity(rider).get::<CenteredAabb>().unwrap();
    assert_eq!(
        aabb.center, k.pos,
        "CenteredAabb mirror updated to synced pos"
    );
}

/// Helper: spawn a mount + rider pair wired the same way the
/// composite-spawn helper does, but using a placeholder mounted
/// brain (Skirmisher with explicit cfg) so the cache check has
/// something concrete to compare against.
fn spawn_pair(app: &mut App, mount_alive: bool, rider_alive: bool) -> (Entity, Entity) {
    app.init_resource::<ambition_sprite_sheet::SpriteContent>();
    let sprite_content = app.world().resource::<ambition_sprite_sheet::SpriteContent>().clone();
    use ambition_characters::brain::{
        ActionSet, Brain, RangedActionSpec, SkirmisherCfg, SkirmisherState, StateMachineCfg,
    };
    let mounted_brain = Brain::StateMachine(StateMachineCfg::Skirmisher {
        cfg: SkirmisherCfg {
            aggressiveness: 1.0,
            aggro_radius: 1200.0,
            standoff_px: 385.0,
            strafe_speed: 230.0,
            fire_cooldown_s: 1.5,
            orbit_drift_rad_s: 0.6,
            ranged_volley: None,
            notice_s: 0.0,
            backs_out_of_melee_gap: false,
        },
        state: SkirmisherState::default(),
    });
    let mounted_action_set = ActionSet {
        ranged: Some(RangedActionSpec::bolt(500.0, 2)),
        ..Default::default()
    };
    let mount_pos = ae::Vec2::new(0.0, 0.0);
    let mount_size = ae::Vec2::new(126.0, 52.0);
    let mut mount_actor = hostile(&sprite_content, "mount", "burning_flying_shark", mount_pos, mount_size);
    // .1 = ActorClusterBundle; BodyHealth (the liveness authority) is at .1.2.
    if !mount_alive {
        mount_actor.1 .2.health.current = 0;
    }
    let mount = app
        .world_mut()
        .spawn((
            mount_actor,
            Mountable::at(ae::Vec2::new(0.0, -40.0)),
            MountSlot { rider: None },
        ))
        .id();

    let rider_pos = ae::Vec2::new(0.0, -40.0);
    let rider_size = ae::Vec2::new(44.0, 78.0);
    let mut rider_actor = hostile(&sprite_content, "rider", "pirate_raider", rider_pos, rider_size);
    // BodyHealth (liveness) at .1.2; ActorSurfaceState at .1.5.
    if !rider_alive {
        rider_actor.1 .2.health.current = 0;
    }
    let rider = app
        .world_mut()
        .spawn((
            rider_actor,
            CenteredAabb::from_center_size(rider_pos, rider_size),
            mounted_brain.clone(),
            mounted_action_set.clone(),
            MountedBrainCache {
                brain: mounted_brain,
                action_set: mounted_action_set,
            },
            // ⛔ THE REAL RELATION, not two of its three components. This
            // built `Mounted + RidingOn` by hand and so began from a state the
            // runtime never installs — which is precisely why the arms below
            // could not see `PoseOwnedExternally` being left on a rider whose
            // mount had died.
            ambition_mount::rider_of(mount),
            // The licence construction verifies on every authored pair; a
            // rearm asks the board law, which reads it.
            CanPilot { classes: vec![MountClass::default()] },
        ))
        .id();
    app.world_mut()
        .entity_mut(mount)
        .insert(MountSlot { rider: Some(rider) });
    (mount, rider)
}

/// Mount's death dissolves the link: the rider is no longer held,
/// brain swaps to the solo PirateRaider Smash, and the Mounted
/// marker is removed. RidingOn + MountSlot stay attached so the
/// same-room reset path can re-arm the link without an id
/// lookup.
#[test]
fn dead_mount_dissolves_link_keeping_records() {
    let mut app = build_app();
    // ⛔ THE BRAIN SWAP IS A SECOND SYSTEM NOW, and this arm asserts it, so it
    // registers the pair the way `CombatSchedulePlugin` chains them. Dropping
    // the reactor here would leave the arm asserting the mounted brain.
    app.add_systems(
        Update,
        (
            enforce_mount_rider_link,
            crate::body::dismounted_rider::rebuild_dismounted_rider_brains,
        )
            .chain(),
    );
    let (mount, rider) = spawn_pair(&mut app, /*mount_alive*/ false, true);

    app.update();

    assert!(
        app.world().entity(rider).get::<RidingOn>().is_some(),
        "RidingOn stays attached so reset can re-arm without id lookup",
    );
    assert!(
        app.world().entity(rider).get::<Mounted>().is_none(),
        "Mounted marker removed on dissolve",
    );
    // ⭐⭐ BOTH HALVES OF THE RELATION, and this is the half that was missing.
    // The statement above hands the rider its solo brain and
    // a released Mount claim; leaving `PoseOwnedExternally` set makes
    // the movement kernel refuse to integrate the locomotion of the body that
    // statement just declared autonomous. See `ambition_mount::RideConstraints`.
    assert!(
        app.world()
            .entity(rider)
            .get::<ambition_platformer2d_core::PoseOwnedExternally>()
            .is_none(),
        "a rider whose mount died still had its pose owned externally — it is \
         autonomous now and nothing else will ever move it",
    );
    let brain = app
        .world()
        .entity(rider)
        .get::<ambition_characters::brain::Brain>()
        .unwrap();
    assert!(
        matches!(
            brain,
            ambition_characters::brain::Brain::StateMachine(
                ambition_characters::brain::StateMachineCfg::MeleeBrute { .. }
            ),
        ),
        "after dismount the rider should be MeleeBrute (explicit chase + swipe)",
    );
    let slot = app.world().entity(mount).get::<MountSlot>().unwrap();
    assert!(
        slot.rider.is_some(),
        "MountSlot.rider stays populated so reset can re-arm",
    );
}

/// The same-room reset brings the mount back, and the ride re-arms WHOLE.
///
/// ⛔⛔ THE MIRROR OF THE DEATH BUG, and it had no coverage at all. The re-arm
/// restored the cached brain, the cached action set and `Mounted`
/// — and left `PoseOwnedExternally` off a body that is being carried again, so
/// the kernel went on integrating the locomotion of a rider the saddle pins
/// every frame. Two authorities over one displacement, which is the exact thing
/// `PoseOwnedExternally` exists to prevent.
///
/// ⭐ THE ARM STARTS FROM A DISSOLVED RIDE, not from a bare spawn: it kills the
/// mount, lets the link dissolve, then heals the mount and drives another tick.
/// A test that installed the dissolved state by hand would be making the same
/// mistake `spawn_pair` used to make.
#[test]
fn a_revived_mount_re_arms_both_halves_of_the_ride() {
    let mut app = build_app();
    app.add_systems(Update, enforce_mount_rider_link);
    let (mount, rider) = spawn_pair(&mut app, /*mount_alive*/ false, true);

    app.update();
    assert!(
        app.world().entity(rider).get::<Mounted>().is_none(),
        "premise: the dead mount must dissolve the ride before it can re-arm",
    );
    // ⛔⛔ AND THE OTHER HALF OF THE PREMISE, WITHOUT WHICH THIS ARM PROVES
    // NOTHING. Measured: with the dissolve reverted to removing `Mounted`
    // alone, `PoseOwnedExternally` is still standing here from the original
    // ride — so the re-arm assertion below passes whether or not the re-arm
    // restores anything, and a poison of the re-arm goes green. The arm has to
    // start from a body that genuinely has no external pose owner.
    assert!(
        app.world()
            .entity(rider)
            .get::<ambition_platformer2d_core::PoseOwnedExternally>()
            .is_none(),
        "premise: the dissolve must have taken the pose constraint off, or the \
         re-arm below is asserting a component nobody removed",
    );

    // The same-room reset path's effect: the mount is alive again.
    {
        let world = app.world_mut();
        let mut entity = world.entity_mut(mount);
        let mut health = entity
            .get_mut::<ambition_characters::actor::BodyHealth>()
            .expect("the mount carries the liveness authority");
        health.health.current = health.health.max;
    }
    app.update();

    assert!(
        app.world().entity(rider).get::<Mounted>().is_some(),
        "the revived mount never re-armed the ride at all",
    );
    assert!(
        app.world()
            .entity(rider)
            .get::<ambition_platformer2d_core::PoseOwnedExternally>()
            .is_some(),
        "the ride re-armed without saying the pose is owned externally — the \
         kernel and the saddle now both move this body",
    );
}

/// Q19b (ADR 0020): a rider whose brain is ASSIGNED keeps it untouched on
/// dismount (its behavior is not derived from a kit, so re-deriving it would be
/// wrong). It still re-grounds (no longer held, `Mounted` removed) and emits
/// `MountDied`, but lands on foot still running its own brain: gnuton stepping
/// off his dead giant.
#[test]
fn boss_rider_keeps_its_brain_and_emits_mount_died_on_dismount() {
    use ambition_characters::brain::Brain;

    #[derive(Resource, Default)]
    struct MountDiedLog(Vec<(Entity, Entity)>);
    fn log_mount_died(
        mut reader: bevy::prelude::MessageReader<MountDied>,
        mut log: ResMut<MountDiedLog>,
    ) {
        for ev in reader.read() {
            log.0.push((ev.mount, ev.rider));
        }
    }

    let mut app = build_app();
    app.init_resource::<MountDiedLog>();
    // The reactor must be registered for this refusal to mean anything.
    // Without it nothing rebuilds any rider's brain, and the assertion below
    // would pass on a world where the rule does not exist.
    app.add_systems(
        Update,
        (
            enforce_mount_rider_link,
            crate::body::dismounted_rider::rebuild_dismounted_rider_brains,
            log_mount_died,
        )
            .chain(),
    );

    // A dead mount + a live mounted rider (default `Dismount` impact).
    let (mount, rider) = spawn_dead_mount_with_impact(&mut app, MountDeathImpact::Dismount);
    // The rider's brain is assigned, as the boss assembly grants it, and
    // distinctive: the dismount rebuild derives a solo melee policy from the
    // rider's kit, so a surviving hand-authored PATROL LANE (a number nothing
    // derives) proves the brain is untouched.
    app.world_mut().entity_mut(rider).insert((
        ambition_characters::brain::AssignedBrain,
        Brain::npc_patrol(AUTHORED_BOSS_LANE_X, 17.0),
    ));

    app.update();

    // Brain untouched: still the authored patrol lane, not a rebuilt solo-melee
    // policy.
    assert!(
        matches!(
            app.world().entity(rider).get::<Brain>().unwrap(),
            Brain::StateMachine(ambition_characters::brain::StateMachineCfg::Patrol { cfg, .. })
                if cfg.lane.center_x == AUTHORED_BOSS_LANE_X
        ),
        "a rider whose brain is assigned must keep it on dismount",
    );
    // Re-grounding still happens: the hold ends, Mounted marker cleared.
    assert!(
        app.world()
            .entity(rider)
            .get::<ae::PoseOwnedExternally>()
            .is_none(),
        "the dismounted boss rider is still held, so gravity cannot bring it to the floor",
    );
    assert!(
        app.world().entity(rider).get::<Mounted>().is_none(),
        "Mounted marker is removed on dismount even for a boss rider",
    );
    // The dissolution fact is announced (Q19a) with both entities.
    let log = app.world().resource::<MountDiedLog>();
    assert_eq!(
        log.0,
        vec![(mount, rider)],
        "MountDied is emitted once, naming the dead mount and its rider",
    );
}

/// ADR 0020 pilot-compatibility: a rider may only pilot mount classes
/// its `CanPilot` set lists. A shark-rider carries `["shark"]` and can
/// board a shark but not a mech.
#[test]
fn can_pilot_matches_authored_classes() {
    let rider = CanPilot {
        classes: vec![MountClass("shark".into())],
    };
    assert!(
        rider.can_pilot(&MountClass("shark".into())),
        "a shark-rider can pilot a shark-class mount",
    );
    assert!(
        !rider.can_pilot(&MountClass("mech".into())),
        "a shark-rider cannot pilot a mech-class mount",
    );
}

/// ADR 0020 default: a mount extends its rider `ControlGrant::Total` and,
/// unless authored otherwise, drops the rider unharmed on death.
#[test]
fn mountable_defaults_are_total_control_and_clean_dismount() {
    let m = Mountable::at(ae::Vec2::ZERO);
    assert_eq!(m.control_grant, ControlGrant::Total);
    assert_eq!(m.death_impact, MountDeathImpact::Dismount);
}

/// Spawn a dead mount carrying `death_impact` + a live mounted rider,
/// mirroring `spawn_pair` but letting the caller set the mount's impact.
fn spawn_dead_mount_with_impact(app: &mut App, death_impact: MountDeathImpact) -> (Entity, Entity) {
    app.init_resource::<ambition_sprite_sheet::SpriteContent>();
    let sprite_content = app.world().resource::<ambition_sprite_sheet::SpriteContent>().clone();
    let mount_pos = ae::Vec2::new(0.0, 0.0);
    let mount_size = ae::Vec2::new(126.0, 52.0);
    let mut mount_actor = hostile(&sprite_content, "mount", "burning_flying_shark", mount_pos, mount_size);
    mount_actor.1 .2.health.current = 0; // mount dead → dissolution fires
    let mut mountable = Mountable::at(ae::Vec2::new(0.0, -40.0));
    mountable.death_impact = death_impact;
    let mount = app
        .world_mut()
        .spawn((mount_actor, mountable, MountSlot { rider: None }))
        .id();

    let rider_pos = ae::Vec2::new(0.0, -40.0);
    let rider_size = ae::Vec2::new(44.0, 78.0);
    let mut rider_actor = hostile(&sprite_content, "rider", "pirate_raider", rider_pos, rider_size);
    // Force a known 5-HP pool so splash arithmetic is deterministic
    // regardless of what the seed default resolves to in a minimal test.
    rider_actor.1 .2 = ambition_characters::actor::BodyHealth::new(
        ambition_characters::actor::Health::new(RIDER_TEST_HP),
    );
    let rider = app
        .world_mut()
        .spawn((
            rider_actor,
            CenteredAabb::from_center_size(rider_pos, rider_size),
            Mounted,
            RidingOn { mount },
        ))
        .id();
    app.world_mut()
        .entity_mut(mount)
        .insert(MountSlot { rider: Some(rider) });
    (mount, rider)
}

const RIDER_TEST_HP: i32 = 5;

fn rider_health(world: &bevy::prelude::World, e: Entity) -> ambition_characters::actor::BodyHealth {
    *world
        .entity(e)
        .get::<ambition_characters::actor::BodyHealth>()
        .expect("rider has BodyHealth")
}

/// ADR 0020: a non-lethal mount `death_impact: Splash(n)` subtracts `n`
/// from the rider's separate HP pool on the death transition, then the
/// rider still dismounts (no longer held, Mounted removed).
#[test]
fn nonlethal_mount_death_splash_damages_the_rider_then_dismounts() {
    let mut app = build_app();
    app.add_systems(Update, enforce_mount_rider_link);
    let (_mount, rider) = spawn_dead_mount_with_impact(&mut app, MountDeathImpact::Splash(2));

    app.update();

    assert_eq!(
        rider_health(app.world(), rider).current(),
        RIDER_TEST_HP - 2,
        "a Splash(2) mount death should take 2 off the rider's HP",
    );
    assert!(
        rider_health(app.world(), rider).alive(),
        "5-HP rider survives a 2-damage splash",
    );
    assert!(
        app.world().entity(rider).get::<Mounted>().is_none(),
        "surviving rider still dismounts (Mounted removed)",
    );
    assert!(
        app.world()
            .entity(rider)
            .get::<ae::PoseOwnedExternally>()
            .is_none(),
        "surviving rider is still held by the dead mount, so it cannot fall",
    );
}

/// ADR 0020: a lethal `death_impact: Splash(n)` (mech explosion) kills the
/// rider — its HP pool drops to non-alive and no solo brain is installed.
#[test]
fn lethal_mount_death_splash_kills_the_rider() {
    let mut app = build_app();
    app.add_systems(Update, enforce_mount_rider_link);
    let (_mount, rider) = spawn_dead_mount_with_impact(&mut app, MountDeathImpact::Splash(99));

    app.update();

    assert!(
        !rider_health(app.world(), rider).alive(),
        "a lethal splash (mech explosion) kills the rider too",
    );
}

/// ADR 0020: the default `Dismount` impact leaves the rider's HP intact —
/// a dead shark drops its rider unharmed.
#[test]
fn dismount_impact_leaves_rider_hp_intact() {
    let mut app = build_app();
    app.add_systems(Update, enforce_mount_rider_link);
    let (_mount, rider) = spawn_dead_mount_with_impact(&mut app, MountDeathImpact::Dismount);

    app.update();

    assert_eq!(
        rider_health(app.world(), rider).current(),
        RIDER_TEST_HP,
        "a clean dismount takes no HP from the rider",
    );
    assert!(app.world().entity(rider).get::<Mounted>().is_none());
}

/// ADR 0020 control routing: with the default `Total` grant, the rider's
/// brain locomotion intent is copied onto the mount (the orbit lives on the
/// rider), while attack/fire intent is NOT copied — the rider fires from the
/// saddle. Runs `steer_mount_from_rider` directly on hand-built control
/// frames so the assertion is about the routing, not the whole brain tick.
///
/// The mount's OWN presses are masked too: its brain keeps ticking under the
/// rider (a cove shark's `ChargeCrash` bites whatever is in range), and a
/// ridden mount does only what its rider asks.
#[test]
fn total_grant_routes_rider_locomotion_to_mount_but_not_fire() {
    use ambition_characters::actor::control::ActorControlFrame;
    use ambition_characters::control::ActorControl;

    let mut app = build_app();
    app.add_systems(Update, steer_mount_from_rider);

    let mount = app
        .world_mut()
        .spawn((
            Mountable::at(ae::Vec2::new(0.0, -40.0)),
            MountSlot { rider: None },
            ActorControl(ActorControlFrame {
                melee_pressed: true,
                special_pressed: true,
                burst_pressed: true,
                fire: Some(ambition_characters::actor::control::ActorFireRequest::world_space(ae::Vec2::new(-1.0, 0.0))),
                ..ActorControlFrame::neutral()
            }),
        ))
        .id();

    let mut rider_frame = ActorControlFrame::neutral();
    rider_frame.jump_pressed = true;
    rider_frame.velocity_target = ae::WorldVec2::new(120.0, -30.0);
    rider_frame.locomotion = ae::LocalAxes::new(1.0, 0.0);
    rider_frame.facing = -1.0;
    rider_frame.fire = Some(
        ambition_characters::actor::control::ActorFireRequest::world_space(
            ae::Vec2::new(1.0, 0.0),
        ),
    );
    let rider = app
        .world_mut()
        .spawn((ambition_mount::rider_of(mount), ActorControl(rider_frame)))
        .id();
    app.world_mut()
        .entity_mut(mount)
        .insert(MountSlot { rider: Some(rider) });

    app.update();

    let mount_frame = app.world().entity(mount).get::<ActorControl>().unwrap().0;
    assert_eq!(
        mount_frame.velocity_target,
        ae::WorldVec2::new(120.0, -30.0),
        "Total grant copies the rider's velocity_target onto the mount",
    );
    assert_eq!(mount_frame.facing, -1.0, "and the rider's facing");
    assert!(
        mount_frame.fire.is_none(),
        "but the mount does NOT inherit the rider's fire intent — the rider fires",
    );
    assert!(
        !mount_frame.melee_pressed && !mount_frame.special_pressed && !mount_frame.burst_pressed,
        "the mount's own brain still pressed while ridden: {mount_frame:?}",
    );
    assert!(mount_frame.jump_pressed, "the rider's jump edge does not reach the mount it steers");
}

/// A mount does not carry its rider into solid: each axis of the pair's travel
/// is limited by the RIDER's clearance, and the rider sits a saddle-height above
/// the mount's own box. MEASURED before: a pirate raider rode inside the ceiling
/// 92% of a fight, and Iron Mary 19% inside a ledge her shark passed under.
#[test]
fn a_mount_travels_no_faster_than_its_rider_has_clearance() {
    use ambition_characters::actor::control::ActorControlFrame;
    use ambition_characters::control::ActorControl;

    // A ceiling (y 0..32) and a ledge (x 600..800, y 300..316).
    let steered = |rider_pos: ae::Vec2, asked: ae::Vec2| -> ae::Vec2 {
        let mut app = build_app();
        app.add_systems(Update, steer_mount_from_rider);
        app.world_mut().spawn((
            ambition_platformer2d_shared_tangle::lifecycle::activation_room_root(ambition_platformer2d_shared_tangle::lifecycle::SessionScopeId(1),),
            ae::RoomGeometry(ae::World::new(
                "lookout",
                ae::Vec2::new(1000.0, 600.0),
                ae::Vec2::new(500.0, 500.0),
                vec![
                    ae::Block::solid("ceiling", ae::Vec2::ZERO, ae::Vec2::new(1000.0, 32.0)),
                    ae::Block::solid("ledge", ae::Vec2::new(600.0, 300.0), ae::Vec2::new(200.0, 16.0)),
                ],
            )),
        ));
        app.world_mut().spawn((
            ambition_platformer2d_shared_tangle::lifecycle::SessionRoot(
                ambition_platformer2d_shared_tangle::lifecycle::SessionScopeId(1),
            ),
        ));
        let mount = app
            .world_mut()
            .spawn((
                Mountable::at(ae::Vec2::new(0.0, -70.0)),
                MountSlot { rider: None },
                ActorControl(ActorControlFrame::neutral()),
            ))
            .id();
        let mut rider_frame = ActorControlFrame::neutral();
        rider_frame.velocity_target = ae::WorldVec2(asked);
        let rider = app
            .world_mut()
            .spawn((
                ambition_mount::rider_of(mount),
                ActorControl(rider_frame),
                ae::BodyKinematics { material: Default::default(), pos: rider_pos, vel: ae::Vec2::ZERO, canonical_size: ae::Vec2::new(40.0, 56.0), facing: 1.0 },
            ))
            .id();
        app.world_mut().entity_mut(mount).insert(MountSlot { rider: Some(rider) });
        app.update();
        app.world().entity(mount).get::<ActorControl>().unwrap().0.velocity_target.vec()
    };
    let under_ceiling = |gap: f32| ae::Vec2::new(300.0, 32.0 + gap + 28.0);
    let up = ae::Vec2::new(0.0, -200.0);
    // 10 px of clearance at a 0.25 s look-ahead allows 40 px/s.
    let tight = steered(under_ceiling(10.0), up);
    assert!((tight.y + 40.0).abs() < 1.0, "a rider 10 px under the ceiling climbs at {} px/s", -tight.y);
    assert!(steered(under_ceiling(0.0), up).y.abs() < 1e-3, "a rider at the ceiling does not climb");
    assert_eq!(steered(under_ceiling(200.0), up), up, "a rider with room to spare climbs as asked");
    // Sideways into the ledge: the rider's box, level with it, 10 px short.
    let beside_ledge = ae::Vec2::new(600.0 - 10.0 - 20.0, 308.0);
    let across = steered(beside_ledge, ae::Vec2::new(200.0, 0.0));
    assert!((across.x - 40.0).abs() < 1.0, "a rider 10 px from a ledge closes at {} px/s", across.x);
    // Under the ledge near its right end, a blocked climb goes round it —
    // toward that end — rather than hanging under it; under the ceiling,
    // whose ends are far, it only stops.
    let under_ledge = ae::Vec2::new(770.0, 316.0 + 5.0 + 28.0);
    let round = steered(under_ledge, up);
    assert!(round.y > -25.0 && round.x > 150.0, "under a ledge near its end the pair goes round: {round:?}");
    assert!(steered(under_ceiling(0.0), up).x.abs() < 1e-3, "under the ceiling it does not slide away");
    // Already inside: never clamped, so the pair can always leave.
    assert_eq!(steered(ae::Vec2::new(700.0, 308.0), up), up, "a rider already in solid is free to leave");
}

/// Coupling keys on the STRUCTURAL facts (both bodies alive + carrying their mount-role
/// components), never on disposition: this rider holds a seat and a `Peaceful` disposition (the
/// shape a possessed / human-driven body has — possession transfers the player brain but never
/// touches disposition; `Peaceful` here proves the coupling ignores disposition entirely). It
/// both (a) STEERS the mount — its locomotion intent flows through `steer_mount_from_rider`
/// onto the mount — and (b) WELDS to the mount — `sync_riders_to_mounts` snaps its pose —
/// identically to the enemy Skirmisher rider.
#[test]
fn a_player_controlled_rider_pilots_the_mount_agnostically() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
    use ambition_characters::actor::control::ActorControlFrame;
    use ambition_characters::control::ActorControl;
    use ambition_characters::control::PlayerSlot;

    let mut app = build_app();
    // The two coupling systems in their schedule order: steer routes the rider's
    // intent onto the mount, then the pose sync welds the rider back on.
    app.add_systems(
        Update,
        (steer_mount_from_rider, sync_riders_to_mounts).chain(),
    );

    let mount_pos = ae::Vec2::new(0.0, 0.0);
    let mount_size = ae::Vec2::new(126.0, 52.0);
    let mount = app
        .world_mut()
        .spawn((
            hostile(&sprite_content, "mount", "burning_flying_shark", mount_pos, mount_size),
            CenteredAabb::from_center_size(mount_pos, mount_size),
            Mountable::at(ae::Vec2::new(0.0, -mount_size.y * 0.5)),
            MountSlot { rider: None },
            ActorControl(ActorControlFrame::neutral()),
        ))
        .id();

    // A hand-authored PLAYER locomotion intent (what the player translator would emit
    // from slot input): drive right at 200 px/s, facing left.
    let mut rider_frame = ActorControlFrame::neutral();
    rider_frame.locomotion = ae::LocalAxes::new(1.0, 0.0);
    rider_frame.velocity_target = ae::WorldVec2::new(200.0, 0.0);
    rider_frame.facing = -1.0;

    let rider_start = ae::Vec2::new(999.0, 999.0);
    let rider_size = ae::Vec2::new(44.0, 78.0);
    // The full actor-cluster body, but spawned with a PLAYER identity: a
    // `Peaceful` disposition + a `DrivingParticipant` instead of the enemy default.
    let (_enemy_disposition, rider_bundle) =
        hostile(&sprite_content, "rider", "pirate_raider", rider_start, rider_size);
    let rider = app
        .world_mut()
        .spawn((
            ambition_combat::components::ActorDisposition::Peaceful,
            rider_bundle,
            CenteredAabb::from_center_size(rider_start, rider_size),
            DrivingParticipant(PlayerSlot::PRIMARY),
            ActorControl(rider_frame),
            ambition_mount::ride_armed(),
            RidingOn { mount },
        ))
        .id();
    app.world_mut()
        .entity_mut(mount)
        .insert(MountSlot { rider: Some(rider) });

    app.update();

    // (a) STEERED: the mount executes the PLAYER rider's locomotion intent.
    let mount_frame = app.world().entity(mount).get::<ActorControl>().unwrap().0;
    assert_eq!(
        mount_frame.velocity_target,
        ae::WorldVec2::new(200.0, 0.0),
        "the mount obeys the player rider's velocity_target — piloting through the control seam",
    );
    assert_eq!(
        mount_frame.facing, -1.0,
        "the mount inherits the player rider's facing",
    );

    // (b) WELDED: the player rider stands on the seat, exactly as an
    // AI rider would — the sync did NOT skip it for being non-hostile.
    let k = rider_kin(app.world(), rider);
    assert_eq!(
        k.pos,
        ae::Vec2::new(0.0, -26.0 - 39.0),
        "the player rider stands on the seat, like an AI rider (controller-agnostic coupling)",
    );
    assert_eq!(
        k.vel,
        ae::Vec2::ZERO,
        "the welded player rider's velocity is zeroed"
    );
}

/// Same-room reset re-arms the link: starting from a dissolved
/// state (mount dead, rider with solo brain), once the mount's
/// `alive` flag is set back to true the enforcer restores the
/// MOUNTED brain + Mounted marker + the hold on the rider.
#[test]
fn reviving_mount_re_arms_rider_to_mounted_brain() {
    let mut app = build_app();
    app.add_systems(Update, enforce_mount_rider_link);
    let (mount, rider) = spawn_pair(&mut app, /*mount_alive*/ false, true);

    // First tick: dissolve.
    app.update();
    assert!(app.world().entity(rider).get::<Mounted>().is_none());

    // Simulate the same-room reset: restore the mount's HP (liveness
    // authority) the way reset_to_spawn would. The enforcer should
    // re-arm the link on the next tick.
    app.world_mut()
        .get_mut::<ambition_characters::actor::BodyHealth>(mount)
        .unwrap()
        .reset();
    app.update();

    assert!(
        app.world().entity(rider).get::<Mounted>().is_some(),
        "Mounted marker should be re-added on revive",
    );
    assert!(
        app.world()
            .entity(rider)
            .get::<ae::PoseOwnedExternally>()
            .is_some(),
        "the re-armed rider must be held again, so the frame gives it no pull",
    );
    let brain = app
        .world()
        .entity(rider)
        .get::<ambition_characters::brain::Brain>()
        .unwrap();
    assert!(
        matches!(
            brain,
            ambition_characters::brain::Brain::StateMachine(
                ambition_characters::brain::StateMachineCfg::Skirmisher { .. }
            ),
        ),
        "after revive the rider's mounted brain (Skirmisher) should be restored",
    );
}

/// A dead rider leaves the saddle: it steers nothing, the mount is free for
/// another rider, and its record stays so a revival takes the saddle back,
/// unless somebody else is riding by then. No shipped rider has a mounted
/// brain cache, so this one has none either.
#[test]
fn a_dead_rider_frees_the_saddle_and_its_revival_takes_it_back() {
    let mut app = build_app();
    app.add_systems(Update, enforce_mount_rider_link);
    let (mount, rider) = spawn_pair(&mut app, /*mount_alive*/ true, /*rider_alive*/ false);
    app.world_mut().entity_mut(rider).remove::<MountedBrainCache>();
    fn health(app: &mut App, body: Entity) -> bevy::prelude::Mut<'_, ambition_characters::actor::BodyHealth> {
        app.world_mut().get_mut::<ambition_characters::actor::BodyHealth>(body).unwrap()
    }
    let seat = |app: &App| app.world().get::<MountSlot>(mount).unwrap().rider;

    app.update();
    assert_eq!(seat(&app), None, "a corpse still holds the saddle");
    assert!(app.world().get::<Mounted>(rider).is_none(), "a corpse still steers its mount");
    assert!(app.world().get::<ae::PoseOwnedExternally>(rider).is_none(), "a corpse is still held in the saddle");
    assert_eq!(app.world().get::<RidingOn>(rider).map(|r| r.mount), Some(mount), "the record a revival re-arms from");
    assert_eq!(active_mount_in(app.world(), rider), None, "a dead rider's reset association reads as an active ride");
    assert!(health(&mut app, mount).alive(), "the mount lives on");

    health(&mut app, rider).reset();
    app.update();
    assert_eq!(seat(&app), Some(rider), "the revived rider did not take its saddle back");
    assert_eq!(active_mount_in(app.world(), rider), Some(mount), "the revival did not re-admit the ride");
    assert!(app.world().get::<Mounted>(rider).is_some());
    assert!(app.world().get::<ae::PoseOwnedExternally>(rider).is_some(), "the revived rider is not held in the saddle");

    // Dead again, and somebody else boards before it comes back.
    let current = health(&mut app, rider).current();
    health(&mut app, rider).damage(current);
    app.update();
    let other = app.world_mut().spawn_empty().id();
    app.world_mut().get_mut::<MountSlot>(mount).unwrap().rider = Some(other);
    health(&mut app, rider).reset();
    app.update();
    assert_eq!(seat(&app), Some(other), "a revival took a saddle somebody else is riding");
    assert!(app.world().get::<Mounted>(rider).is_none());
    assert!(app.world().get::<RidingOn>(rider).is_none(), "a record that re-arms nothing still reads as a ride");
}

/// A boss rider whose `hand_slam` strike routes to a giant's two hands: the
/// limb-routing seam's own fixture.
///
/// ⛔ NOT THE SHIPPED GNU-TON ANY MORE. He was this seam's only user, and he now
/// conducts his fists in content (`ambition_content::bosses::gnu_ton`) with no
/// route and no host strike. The router, the verb map and the dismount bridge are
/// still engine vocabulary, so their tests keep them honest on a profile that
/// states the routing here instead of borrowing it from content that stopped
/// saying it.
fn limb_routed_rider() -> ambition_boss_encounter::BossProfile {
    use ambition_characters::actor::limb::{LimbMotion, LimbRoute};
    use ambition_characters::actor::limb::LimbSlot;
    let mut profile = ambition_boss_encounter::BossProfile::from_id(
        ambition_boss_encounter::test_boss_catalog(),
        "gnu_ton_rider",
    )
    .expect("the rider profile loads");
    // Its one attack: the verb map can only pick a move that the pattern has.
    profile.behavior.attack_pattern = ambition_characters::brain::boss_pattern::BossAttackPattern::Cycle {
        attacks: vec![ambition_characters::brain::BossAttackProfile::Strike("hand_slam".into())],
        windup_s: 0.3,
        active_s: 0.3,
        cooldown_s: 0.5,
    };
    profile.behavior.possessed_verbs = vec![("attack_down".into(), "hand_slam".into())];
    profile.behavior.limb_routing = vec![(
        "hand_slam".into(),
        LimbRoute {
            slots: vec![LimbSlot::HAND_LEFT, LimbSlot::HAND_RIGHT],
            motion: LimbMotion::SlamDown,
        },
    )];
    profile
}

/// G2-archetypes end-to-end (ADR 0020; Q19): a giant mount + boss rider pair,
/// exercised through the whole dismount→on-foot bridge.
///
///   * `npc_giant_gnu` resolves a character sprite (the mount renders via the
///     character-sprite path, not the boss split-overlay), and
///   * linking the pair and killing the mount drives the Q19 bridge: the boss
///     dismounts KEEPING its Brain (the assigned-brain rule), the hold ends, and
///     a `mount_died` External trigger advances its phase.
///
/// ⚠ The trigger is stated HERE. The shipped GNU-ton's giant cannot die (the
/// conductor holds it untouchable), so his encounter no longer authors one; the
/// bridge is engine vocabulary and is pinned on its own terms.
#[test]
fn giant_gnu_mount_and_gnu_ton_rider_dismount_bridge_end_to_end() {

    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
    use ambition_boss_encounter::{
        BossEncounterPhase, BossProfile, PhaseTrigger, PhaseTriggerCondition,
    };
    use ambition_characters::brain::Brain;

    // (1) The giant's "I am a rideable giant-class mount, and touching me does not hurt"
    // assertion lives with the CHARACTER now, in `ambition_content`'s
    // `the_giant_gnu_authors_the_mount_its_archetype_row_used_to`. What this test is for is the
    // mount/rider BRIDGE below, which needs no shipped content at all.

    // (2) The `npc_giant_gnu` catalog id resolves a character sprite — the mount
    // renders through the character-sprite path. Gated on the baked sheet being
    // present (sprites are gitignored/regenerated; a fresh clone has none).
    if ambition_sprite_sheet::character::sheets::record_for_sheet_key(&sprite_content, "giant_gnu").is_some() {
        assert!(
            ambition_platformer2d_assets::character_sprites::sheet_for_character_id_in(&sprite_content,
                &Default::default(),
                &crate::character_roster::catalog(),
                "npc_giant_gnu",
            )
            .is_some(),
            "npc_giant_gnu should resolve the baked giant_gnu sheet spec",
        );
    }

    // (3) A rider whose encounter answers `mount_died` with an on-foot phase.
    // The profile lends its encounter data only: the shipped GNU-ton fights
    // beside his giant and holds no licence to ride it (2026-12-11); this
    // rider is given one below, as a boss assembly gives a riding boss.
    let profile = BossProfile::from_id(
        ambition_boss_encounter::test_boss_catalog(),
        "gnu_ton_rider",
    )
    .expect("gnu_ton_rider boss profile+encounter are authored");
    let mut triggers = PhaseTrigger::intrinsic_from_spec(&profile.encounter);
    triggers.push(PhaseTrigger {
        when: PhaseTriggerCondition::External("mount_died".into()),
        from: Vec::new(),
        to: BossEncounterPhase::Enrage,
        lock: 0.0,
    });

    // (4) Spawn the REAL pair, link it, kill the mount, and tick the whole
    // bridge (dissolution + boss-encounter notify) in one update.
    let mut app = build_app();
    app.add_systems(
        Update,
        (
            enforce_mount_rider_link,
            ambition_boss_encounter::notify_bosses_on_mount_death,
        )
            .chain(),
    );

    // The giant_gnu MOUNT — spawned already dead so the dissolution fires this
    // frame. Rideable "giant" class + the standard MountSlot back-reference.
    let mount_pos = ae::Vec2::new(0.0, 0.0);
    let mount_size = ae::Vec2::new(220.0, 220.0);
    let mut mount_actor = hostile(&sprite_content, "fixture_giant", "fixture_giant", mount_pos, mount_size);
    mount_actor.1 .2.health.current = 0; // dead → dissolution fires
    let mut mountable = Mountable::at(ae::Vec2::new(0.0, -140.0));
    mountable.class = MountClass("giant".into());
    let mount = app
        .world_mut()
        .spawn((mount_actor, mountable, MountSlot { rider: None }))
        .id();

    // The gnu_ton_rider BOSS — a live mounted rider carrying the authored
    // encounter phase state (at Phase1) + a distinctive authored patrol lane
    // so a surviving marker proves the assigned-brain rule. The dismount
    // rebuild would produce a `Brain::StateMachine`, so `Player` surviving is
    // load-bearing.
    let rider_pos = ae::Vec2::new(0.0, -140.0);
    let rider_size = ae::Vec2::new(54.0, 96.0);
    let rider_actor = hostile(&sprite_content, "gnu_ton_rider", "gnu_ton_rider", rider_pos, rider_size);
    let (boss_encounter, _hp) = ambition_boss_encounter::test_support::test_boss_status_with(
        profile.encounter.max_hp,
        BossEncounterPhase::Phase1,
        triggers,
    );
    let boss_config = ambition_boss_encounter::BossConfig {
        id: "gnu_ton_rider".into(),
        name: profile.display_name.clone(),
        spawn: rider_pos,
        practice: false,
        wakes_after: None,
        brain: ambition_entity_catalog::placements::BossBrain::Dormant,
        behavior: profile.behavior.clone(),
        seed: ambition_boss_encounter::BossSeed {
            encounter: profile.encounter.clone(),
            reward: profile.reward.clone(),
        },
    };
    let rider = app
        .world_mut()
        .spawn((
            rider_actor,
            CenteredAabb::from_center_size(rider_pos, rider_size),
            boss_encounter,
            boss_config,
            // What the boss assembly grants beside the config.
            ambition_characters::brain::AssignedBrain,
            Brain::npc_patrol(AUTHORED_BOSS_LANE_X, 17.0),
            CanPilot {
                classes: vec![MountClass("giant".into())],
            },
            Mounted,
            RidingOn { mount },
        ))
        .id();
    app.world_mut()
        .entity_mut(mount)
        .insert(MountSlot { rider: Some(rider) });

    app.update();

    // The boss kept its authored Brain (assigned-brain rule, Q19b) — not a rebuilt
    // solo StateMachine.
    assert!(
        matches!(
            app.world().entity(rider).get::<Brain>().unwrap(),
            Brain::StateMachine(ambition_characters::brain::StateMachineCfg::Patrol { cfg, .. })
                if cfg.lane.center_x == AUTHORED_BOSS_LANE_X
        ),
        "the dismounted gnu_ton_rider boss must keep its authored Brain",
    );
    // The hold ends so the scholar falls off the dead giant.
    assert!(
        app.world()
            .entity(rider)
            .get::<ae::PoseOwnedExternally>()
            .is_none(),
        "the dismounted boss is still held, so it cannot land on foot",
    );
    // Mounted marker cleared.
    assert!(
        app.world().entity(rider).get::<Mounted>().is_none(),
        "the Mounted marker is removed on dismount",
    );
    // And the phase advanced to the authored on-foot mini-phase via mount_died.
    let phase = app
        .world()
        .entity(rider)
        .get::<ambition_boss_encounter::BossEncounter>()
        .unwrap()
        .encounter
        .as_ref()
        .unwrap()
        .phase;
    assert_eq!(
        phase,
        BossEncounterPhase::Enrage,
        "mount death must flip the rider boss into its authored on-foot phase",
    );
}

/// Q18 (G3) end-to-end: a rider boss's `hand_slam` strike ROUTES to the
/// giant mount's two hand limbs. Spawns the rig the way the spawn hook wires it —
/// a giant carrying `LimbRig` + `LimbIntents` + `LimbRouteState`, two hand limb
/// bodies, and a linked rider boss whose `BossConfig` carries the authored
/// `limb_routing` — then drives the rider into a `hand_slam` Active window and runs
/// the real `route_boss_strikes_to_limbs` + `fan_out_limb_intents` seam.
///
/// Asserts the router BRIDGES the RidingOn/MountSlot link (attack state on the
/// RIDER, limbs on the MOUNT) and yields divergent limb intents: both hands drive
/// DOWN (+gravity) with a `melee_pressed` strike edge for `SlamDown`. Then, with no
/// active strike, the same limbs fall back to their home-station intent.
#[test]
fn gnu_ton_rider_hand_slam_routes_both_giant_hands_downward_with_a_strike_edge() {
    use crate::body::route_boss_strikes_to_limbs;
    use ambition_characters::actor::control::ActorControlFrame;
    use ambition_characters::actor::limb::{
        fan_out_limb_intents, Limb, LimbIntents, LimbRig, LimbRouteState,
    };
    use ambition_characters::brain::{BossAttackProfile, BossAttackState};
    use ambition_characters::control::ActorControl;

    let profile = limb_routed_rider();

    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.add_systems(
        Update,
        (route_boss_strikes_to_limbs, fan_out_limb_intents).chain(),
    );

    // The GIANT mount at origin, grounded (floor normal points up → gravity down).
    let giant_pos = ae::Vec2::ZERO;
    let giant = app
        .world_mut()
        .spawn((
            BodyKinematics { material: Default::default(),
                pos: giant_pos,
                vel: ae::Vec2::ZERO,
                canonical_size: ae::Vec2::new(220.0, 220.0),
                facing: 1.0,
            },
            ActorSurfaceState {
                surface_normal: ae::Vec2::new(0.0, -1.0),
                gravity_scale: 1.0,
            },
            LimbIntents::default(),
            LimbRouteState::default(),
            MountSlot { rider: None },
        ))
        .id();

    // Two hand limbs displaced 15px BELOW their home anchors, so the idle
    // station-keeping (velocity steers back toward home) is a non-trivial value.
    let home_l = ae::Vec2::new(-60.0, 20.0);
    let home_r = ae::Vec2::new(60.0, 20.0);
    let spawn_hand = |app: &mut App, slot, home: ae::Vec2| {
        app.world_mut()
            .spawn((
                Limb {
                    of: giant,
                    slot,
                    home_offset: home,
                },
                BodyKinematics {
                    pos: giant_pos + home + ae::Vec2::new(0.0, 15.0),
                    ..Default::default()
                },
                ActorControl(ActorControlFrame::neutral()),
            ))
            .id()
    };
    let hand_l = spawn_hand(&mut app, LimbSlot::HAND_LEFT, home_l);
    let hand_r = spawn_hand(&mut app, LimbSlot::HAND_RIGHT, home_r);
    app.world_mut().entity_mut(giant).insert(LimbRig {
        limbs: [
            (LimbSlot::HAND_LEFT, hand_l),
            (LimbSlot::HAND_RIGHT, hand_r),
        ]
        .into_iter()
        .collect(),
    });

    // The RIDER carries its routing in limb vocabulary (what a boss's
    // behaviour grants it) and is driven into a hand_slam ACTIVE window (the
    // sim-owned BossAttackState projection). The router reads nothing else of
    // it, so the fixture states no boss.
    let mut attack = BossAttackState::default();
    attack.active_profile = Some(BossAttackProfile::Strike("hand_slam".into()));
    attack.active_elapsed = 1.7;
    attack.active_remaining = 0.3;
    let rider = app
        .world_mut()
        .spawn((
            attack,
            ambition_characters::actor::limb::LimbRouting(profile.behavior.limb_routing.clone()),
            RidingOn { mount: giant },
        ))
        .id();
    app.world_mut()
        .entity_mut(giant)
        .insert(MountSlot { rider: Some(rider) });

    app.update();

    // Both hands drove DOWN (+y = gravity) and fired the strike edge (SlamDown at
    // Active onset) — divergent, purely-vertical slam intents, not station-keeping.
    let l = app.world().get::<ActorControl>(hand_l).unwrap().0;
    let r = app.world().get::<ActorControl>(hand_r).unwrap().0;
    assert!(
        l.velocity_target.y > 0.0 && r.velocity_target.y > 0.0,
        "both giant hands slam DOWNWARD for a routed hand_slam (l={:?} r={:?})",
        l.velocity_target,
        r.velocity_target,
    );
    assert!(
        l.melee_pressed && r.melee_pressed,
        "both hands fire a melee_pressed strike edge at the Active onset",
    );
    assert!(
        l.velocity_target.x.abs() < 1.0 && r.velocity_target.x.abs() < 1.0,
        "SlamDown is purely vertical (no lateral drift)",
    );

    // With NO active strike, the same limbs fall back to their HOME-station intent:
    // no strike edge, and the velocity steers back UP toward the home anchor (the
    // limb sits 15px below home, so the corrective is negative-y).
    app.world_mut()
        .get_mut::<BossAttackState>(rider)
        .unwrap()
        .clear();
    app.update();
    let l = app.world().get::<ActorControl>(hand_l).unwrap().0;
    assert!(
        !l.melee_pressed,
        "no active strike → no strike edge on the idle limb",
    );
    assert!(
        l.velocity_target.y < 0.0,
        "an idle limb station-keeps toward its home anchor (steers back up)",
    );
}

/// G5 (R10.6) — the payoff, end-to-end from the CONTROLLER: possess the
/// gnu_ton_rider boss aboard the giant, hold down+attack, and the giant's
/// hands slam. The full chain in one headless app, every production system:
///
///   controller (`SlotControls`) → the seat's control frame
///   (`tick_controlled_brains`) → the common trigger over the boss's bound
///   verbs (`attack_down` → `hand_slam`, `bind_possessed_verbs`;
///   `trigger_moveset_moves` starts the move at its strike) → `advance_move_playback` →
///   `project_boss_attack_state_from_move` (sim-owned read-model) →
///   `route_boss_strikes_to_limbs` (bridges the RidingOn/MountSlot link) →
///   `fan_out_limb_intents` (writes the hands' `ActorControl`).
///
/// The verb map and the limb routing are [`limb_routed_rider`]'s; the moveset is
/// the production `boss_attack_moveset` build.
#[test]
fn a_possessing_player_slams_the_giants_hands_via_the_verb_map() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
    use crate::body::route_boss_strikes_to_limbs;
    use ambition_boss_encounter::{BossEncounterPhase, PhaseTrigger};
    use ambition_characters::actor::control::ActorControlFrame;
    use ambition_characters::actor::limb::{
        fan_out_limb_intents, Limb, LimbIntents, LimbRig, LimbRouteState,
    };
    use ambition_characters::brain::{BossAttackIntent, BossAttackState, BossCapability, Brain};
    use ambition_characters::control::ActorControl;
    use ambition_characters::control::{PlayerSlot, SlotControls};

    let profile = limb_routed_rider();

    let mut app = App::new();
    app.insert_resource(ambition_characters::actor::character_catalog::CharacterCatalog::empty());
    app.init_resource::<ambition_sprite_sheet::character::sheets::AuthoredSheets>();
    app.init_resource::<ambition_combat::authored_volumes::AuthoredAttackVolumeResolver>();
    app.add_plugins(MinimalPlugins);
    app.init_resource::<ambition_time::WorldTime>();
    {
        let mut wt = app.world_mut().resource_mut::<ambition_time::WorldTime>();
        wt.set_sim_dt(0.05);
        wt.set_wall_dt(0.05);
    }
    ambition_platformer2d_shared_tangle::lifecycle::insert_live_room_component(
        app.world_mut(),
        ambition_platformer2d_core::RoomGeometry(ae::World::new(
            "g5",
            ae::Vec2::new(2000.0, 2000.0),
            ae::Vec2::new(1000.0, 1000.0),
            vec![],
        )),
    );
    ambition_platformer2d_shared_tangle::lifecycle::insert_live_room_component(app.world_mut(), ambition_platformer2d_shared_tangle::feature_overlay::FeatureEcsWorldOverlay::default());
    // The CONTROLLER: slot 0 holds down + attack (axis_y = +1 is toward-feet
    // under default gravity — the down-tilt).
    let mut controls = SlotControls::default();
    let mut input = ambition_platformer2d_core::ControlFrame::default();
    input.set_pressed(ControlButton::ATTACK, true);
    input.axis_y = 1.0;
    controls.set(PlayerSlot(0), input);
    app.insert_resource(controls);
    app.add_message::<ambition_combat::moveset::MoveEventMessage>();
    app.add_message::<ambition_vfx::vfx::VfxInRoom>();
    app.add_systems(
        Update,
        (
            crate::control::tick_controlled_brains,
            ambition_combat::moveset::resolve_attack_gestures,
            ambition_combat::moveset::buffer_combat_action_presses,
            ambition_combat::moveset::trigger_moveset_moves,
            ambition_combat::moveset::advance_move_playback,
            ambition_boss_encounter::ecs::project_boss_attack_state_from_move,
            route_boss_strikes_to_limbs,
            fan_out_limb_intents,
        )
            .chain(),
    );

    // The GIANT mount + two hand limbs (the G3 rig shape).
    let giant_pos = ae::Vec2::new(1000.0, 1200.0);
    let giant = app
        .world_mut()
        .spawn((
            BodyKinematics { material: Default::default(),
                pos: giant_pos,
                vel: ae::Vec2::ZERO,
                canonical_size: ae::Vec2::new(220.0, 220.0),
                facing: 1.0,
            },
            ActorSurfaceState {
                surface_normal: ae::Vec2::new(0.0, -1.0),
                gravity_scale: 1.0,
            },
            LimbIntents::default(),
            LimbRouteState::default(),
            MountSlot { rider: None },
        ))
        .id();
    let spawn_hand = |app: &mut App, slot, home: ae::Vec2| {
        app.world_mut()
            .spawn((
                Limb {
                    of: giant,
                    slot,
                    home_offset: home,
                },
                BodyKinematics {
                    pos: giant_pos + home,
                    ..Default::default()
                },
                ActorControl(ActorControlFrame::neutral()),
            ))
            .id()
    };
    let hand_l = spawn_hand(&mut app, LimbSlot::HAND_LEFT, ae::Vec2::new(-60.0, 20.0));
    let hand_r = spawn_hand(&mut app, LimbSlot::HAND_RIGHT, ae::Vec2::new(60.0, 20.0));
    app.world_mut().entity_mut(giant).insert(LimbRig {
        limbs: [
            (LimbSlot::HAND_LEFT, hand_l),
            (LimbSlot::HAND_RIGHT, hand_r),
        ]
        .into_iter()
        .collect(),
    });

    // The POSSESSED rider boss: the real cluster components + the production
    // moveset built from its authored repertoire, driven by seat 0.
    let rider_pos = giant_pos + ae::Vec2::new(0.0, -140.0);
    let capability = BossCapability {
        specials: profile
            .behavior
            .attack_pattern
            .attacks()
            .iter()
            .map(|p| (p.clone(), 0.3))
            .collect(),
    };
    let mut moveset = ambition_boss_encounter::attack_moveset::boss_attack_moveset(
        &ambition_characters::brain::boss_pattern::BossBeat::of_capability(&capability, &[]),
        &profile.behavior,
        ae::Vec2::new(54.0, 96.0),
    )
    .expect("the rider's authored strikes build a moveset");
    ambition_boss_encounter::attack_moveset::bind_possessed_verbs(
        &mut moveset,
        &profile.behavior,
        &capability,
    );
    let (boss_encounter, _hp) = ambition_boss_encounter::test_support::test_boss_status_with(
        profile.encounter.max_hp,
        BossEncounterPhase::Phase1,
        PhaseTrigger::intrinsic_from_spec(&profile.encounter),
    );
    let rider_actor = hostile(&sprite_content,
        "gnu_ton_rider",
        "gnu_ton_rider",
        rider_pos,
        ae::Vec2::new(54.0, 96.0),
    );
    let rider = app
        .world_mut()
        .spawn((
            rider_actor,
            boss_encounter,
            // What the assembly grants beside the config: the routing the
            // limb router reads.
            ambition_characters::actor::limb::LimbRouting(profile.behavior.limb_routing.clone()),
            ambition_boss_encounter::BossConfig {
                id: "gnu_ton_rider".into(),
                name: profile.display_name.clone(),
                spawn: rider_pos,
                practice: false,
                wakes_after: None,
                brain: ambition_entity_catalog::placements::BossBrain::Dormant,
                behavior: profile.behavior.clone(),
                seed: ambition_boss_encounter::BossSeed {
                    encounter: profile.encounter.clone(),
                    reward: profile.reward.clone(),
                },
            },
            // the SEAT is what makes this boss possessed; its own `Brain` stays
            // put and simply stops deciding while a person is driving.
            (Brain::stand_still(), DrivingParticipant(PlayerSlot(0))),
            ActorControl(ActorControlFrame::neutral()),
            BossAttackIntent::default(),
            BossAttackState::default(),
            capability,
            (moveset, ambition_combat::components::PressesEnterAtStrike),
            ambition_characters::actor::ActorFaction::Boss,
            ambition_combat::components::ActorTarget::default(),
            ambition_platformer2d_shared_tangle::lifecycle::FeatureSimEntity,
            Mounted,
            RidingOn { mount: giant },
        ))
        .id();
    app.world_mut()
        .entity_mut(giant)
        .insert(MountSlot { rider: Some(rider) });
    // The frame its seat's stick is read in, as the frame phase publishes it.
    app.world_mut().entity_mut(rider).insert((
        ambition_platformer2d_shared_tangle::frame_env::ResolvedMotionFrame::default(),
        ambition_platformer2d_core::BodyEffects::default(),
    ));

    app.update();

    // The controller press became the rider's hand_slam MOVE through the common
    // trigger, started at its strike edge (a press skips the telegraph).
    let pb = app
        .world()
        .get::<ambition_combat::moveset::MovePlayback>(rider)
        .expect("down+attack starts the rider's hand_slam move");
    assert_eq!(pb.spec.id, "hand_slam", "the G5 verb map picked hand_slam");

    // And the giant's hands slammed: both limbs drive DOWN (+y = gravity) with
    // the melee strike edge — the controller reached the limbs through every
    // production seam in between.
    let l = app.world().get::<ActorControl>(hand_l).unwrap().0;
    let r = app.world().get::<ActorControl>(hand_r).unwrap().0;
    assert!(
        l.velocity_target.y > 0.0 && r.velocity_target.y > 0.0,
        "both giant hands slam downward from the possessed press (l={:?} r={:?})",
        l.velocity_target,
        r.velocity_target,
    );
    assert!(
        l.melee_pressed && r.melee_pressed,
        "both hands fire the strike edge at the possessed slam's Active onset",
    );

    // Release the button: the move plays out (0.3s at
    // 0.05/frame), and the hands return to station-keeping — no stale slam.
    app.world_mut()
        .resource_mut::<SlotControls>()
        .set(PlayerSlot(0), ambition_platformer2d_core::ControlFrame::default());
    for _ in 0..10 {
        app.update();
    }
    assert!(
        app.world()
            .get::<ambition_combat::moveset::MovePlayback>(rider)
            .is_none(),
        "the slam move finished and was removed",
    );
    let l = app.world().get::<ActorControl>(hand_l).unwrap().0;
    assert!(
        !l.melee_pressed,
        "idle hands carry no strike edge after the move ends",
    );
}
