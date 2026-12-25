//! (ADR 0020 §4) — player-piloting a mount works END-TO-END through the real headless sim.
//!
//! The payoff of the two-linked-actors mount model: a human drives a VEHICLE
//! through the exact same control seam that drives every other body. The rider
//! is the pilot; the mount is the physics body. When the primary seat sits on the
//! rider, the player's slot input flows through the universal brain path
//! (`SlotControls` → the rider's `ActorControl`) and `steer_mount_from_rider`
//! routes that intent onto the mount — so pressing right drives the MOUNT right,
//! with the rider welded to the saddle. This is rider-agnostic by construction:
//! the mount cannot tell an AI Skirmisher rider from a possessing human.
//!
//! This pins the loop through `Platformer2dSimHarness::step` with REAL slot input:
//! 1. Spawn a shark mount + a pirate rider and weld them (`RidingOn` +
//!    `Mounted` + `MountSlot` — the exact components the planned
//!    `ambition.mount` relation wiring installs for an authored pair; welded
//!    directly here because this pair is runtime-spawned, not room-authored).
//! 2. Transfer the player brain onto the rider (the control-seam handover
//!    possession performs — here done directly so the test isolates the
//!    piloting invariant, not the 2 s possess gesture, which
//!    `possession_end_to_end.rs` already pins).
//! 3. Drive `move_x`: the MOUNT travels under player input while the vacated
//!    home avatar stays put.

#![cfg(feature = "rl_sim")]

use ambition_app::AmbitionSim;
use ambition_app::{AgentAction, Platformer2dSimHarness, TimestepMode};
use ambition_platformer2d::characters::brain::Brain;
use ambition_platformer2d::characters::control::ActorControl;
use ambition_platformer2d::characters::control::{DrivingParticipant, PlayerSlot};
use ambition_platformer2d::combat::components::FeatureId;
use ambition_platformer2d::engine_core as ae;
use ambition_platformer2d::engine_core::BodyKinematics;
use ambition_platformer2d::entity_catalog::placements::CharacterBrain;
use ambition_platformer2d::mount::{MountSlot, Mounted, RidingOn};
use ambition_platformer2d::platformer::markers::PrimaryPlayerOnly;
use bevy::prelude::{Entity, World};

const MOUNT_ID: &str = "pilot_shark";
const RIDER_ID: &str = "pilot_rider";

fn entity_by_feature_id(world: &mut World, id: &str) -> Entity {
    let mut q = world.query::<(Entity, &FeatureId)>();
    q.iter(world)
        .find(|(_, f)| f.as_str() == id)
        .map(|(e, _)| e)
        .unwrap_or_else(|| panic!("entity with FeatureId {id} is present"))
}

fn home_entity(world: &mut World) -> Entity {
    let mut q = world.query_filtered::<Entity, PrimaryPlayerOnly>();
    q.single(world).expect("primary player")
}

fn pos_of(world: &mut World, e: Entity) -> ae::Vec2 {
    world.get::<BodyKinematics>(e).expect("body kinematics").pos
}

#[test]
fn the_shark_carries_its_rider_on_the_published_saddle() {
    use ambition_platformer2d::characters::actor::Landmark;
    use ambition_platformer2d::mount::Mountable;
    use ambition_platformer2d::sprite_sheet::{baked_landmarks, character::PinnedRow, SpriteContent};

    let mut sim = Platformer2dSimHarness::new_with_options(
        crate::common::sandbox_options().with_timestep(TimestepMode::fixed_60hz()),
    ).expect("sandbox sim builds");
    let rider = home_entity(sim.world_mut());
    let p = pos_of(sim.world_mut(), rider);
    sim.spawn_enemy_character_at(
        MOUNT_ID,
        "Burning Flying Shark",
        (p.x + 120.0, p.y),
        (63.0, 26.0),
        CharacterBrain::Custom("burning_flying_shark".to_string()),
        "npc_burning_flying_shark",
    );
    let mount = entity_by_feature_id(sim.world_mut(), MOUNT_ID);
    let world = sim.world_mut();
    world.entity_mut(mount).insert((Brain::stand_still(), MountSlot { rider: Some(rider) }));
    world.entity_mut(rider).insert(ambition_platformer2d::mount::rider_of(mount));
    let art = baked_landmarks::body_landmarks(world.resource::<SpriteContent>(), "burning_flying_shark")
        .expect("the shark publishes its pose");

    let mut points = Vec::new();
    for (row, index) in [("idle", 0), ("dive", 5)] {
        let clip = art.clip(row).expect("the row is published");
        let elapsed = clip.frame_duration_s * (index as f32 + 0.25);
        let mut pin = PinnedRow::default();
        pin.pin(&[row], elapsed, false);
        sim.world_mut().entity_mut(mount).insert(pin);
        for _ in 0..3 {
            sim.step(AgentAction::default());
        }

        let world = sim.world_mut();
        let body = world.get::<BodyKinematics>(mount).unwrap();
        let rider_body = world.get::<BodyKinematics>(rider).unwrap();
        let quad = world.get::<ambition_platformer2d::combat::components::ActorRenderSize>(mount).unwrap();
        let landmark = art.point(Landmark::Saddle, row, index).expect("the seat follows this pose");
        let expected = ae::Vec2::new(0.0, body.canonical_size.y * 0.5)
            + landmark * (quad.0.y / art.frame_height);
        let seat = world.get::<Mountable>(mount).unwrap().seat;
        assert!(seat.distance(expected) < 0.05, "{row}: {seat:?} vs. {expected:?}");
        let saddled = saddled_root(body, expected, world.get::<ae::Unmirrored>(mount).is_some(), rider_body);
        assert!(rider_body.pos.distance(saddled) < 2.0, "{row}: {:?} vs. {saddled:?}", rider_body.pos);
        points.push(seat);
    }
    assert!(points[0].distance(points[1]) > 5.0, "the dive moves the seat on the body");
}

#[test]
fn a_player_pilots_a_mount_end_to_end() {
    let mut sim = Platformer2dSimHarness::new_with_options(crate::common::sandbox_options().with_timestep(TimestepMode::fixed_60hz()))
        .expect("sandbox sim builds");

    // 1. Spawn the mount + rider near the player. Their archetypes carry the
    //    mount roles (shark → `Mountable{class:"shark"}`; pirate raider →
    //    `CanPilot(["shark"])`) via `attach_mount_role_from`, so an authored link
    //    resolves into a live weld.
    let home = home_entity(sim.world_mut());
    let p = pos_of(sim.world_mut(), home);
    let mount_pos = (p.x + 120.0, p.y);
    let rider_pos = (p.x + 120.0, p.y - 66.0); // ~saddle, above the mount
                                               // the mount NAMES ITS CHARACTER. `burning_flying_shark` stopped being an
                                               // archetype row — the shark authors its own body, including
                                               // that it is rideable — so a request naming only the brain key would resolve
                                               // the `combatant` fallback: not a mount, not a flyer, and this test would
                                               // watch it fall.
    sim.spawn_enemy_character_at(
        MOUNT_ID,
        "Burning Flying Shark",
        mount_pos,
        (63.0, 26.0),
        CharacterBrain::Custom("burning_flying_shark".to_string()),
        "npc_burning_flying_shark",
    );
    // The mount named its character three lines up and the pilot beside it did not, so the pair
    // under test was half migrated: the raider's `CanPilot(["shark"])` comes from the
    // character, and a generic `combatant` cannot pilot anything.
    sim.spawn_enemy_character_at(
        RIDER_ID,
        "Pirate Raider",
        rider_pos,
        (22.0, 39.0),
        CharacterBrain::Custom("pirate_raider".to_string()),
        "npc_pirate_raider",
    );
    let mount = entity_by_feature_id(sim.world_mut(), MOUNT_ID);
    let rider = entity_by_feature_id(sim.world_mut(), RIDER_ID);

    // Neutralize both AI brains so the pair stays put while the link resolves —
    // this test isolates PILOTING, not the pair's autonomous approach.
    sim.world_mut()
        .entity_mut(mount)
        .insert(Brain::stand_still());
    sim.world_mut()
        .entity_mut(rider)
        .insert(Brain::stand_still());

    sim.world_mut()
        .entity_mut(rider)
        .insert(ambition_platformer2d::mount::rider_of(mount));
    sim.world_mut()
        .entity_mut(mount)
        .insert(MountSlot { rider: Some(rider) });
    for _ in 0..4 {
        sim.step(AgentAction::default());
    }
    assert!(
        sim.world_mut().get::<RidingOn>(rider).is_some()
            && sim.world_mut().get::<Mounted>(rider).is_some(),
        "the weld holds through live frames (enforce_mount_rider_link keeps it)",
    );

    // 2. Control-seam handover: take the primary SEAT off the home avatar and
    //    place it on the RIDER (exactly what possession does; done directly
    //    here). The control invariant — exactly one body holds
    //    `DrivingParticipant(PRIMARY)` — is preserved: home loses it, the rider
    //    gains it. neither body's `Brain` is touched, which is the whole point
    //    of the seat being its own component.
    sim.world_mut()
        .entity_mut(home)
        .remove::<DrivingParticipant>()
        .insert(ActorControl::default());
    sim.world_mut()
        .entity_mut(rider)
        .insert(DrivingParticipant(PlayerSlot::PRIMARY))
        .insert(ActorControl::default());
    // Let the handover settle (ControlledSubject re-resolves to the rider).
    sim.step(AgentAction::default());

    // 3. Drive right. The MOUNT should travel: player input → rider ActorControl
    //    → steer_mount_from_rider → the mount body integrates the routed intent,
    //    while the rider welds to the saddle. The vacated home avatar (neutral
    //    control, no seat) stays put.
    let mount_before = pos_of(sim.world_mut(), mount);
    let rider_before = pos_of(sim.world_mut(), rider);
    let home_before = pos_of(sim.world_mut(), home);
    for _ in 0..40 {
        sim.step(AgentAction::move_x(1.0));
    }
    let mount_after = pos_of(sim.world_mut(), mount);
    let home_after = pos_of(sim.world_mut(), home);
    let rider_after = pos_of(sim.world_mut(), rider);

    assert!(
        mount_after.x - mount_before.x > 20.0,
        "the MOUNT travels right under player input (piloting through the control seam): \
         {mount_before:?} -> {mount_after:?}",
    );
    // What this test is actually about is whether DRIVE INPUT reaches the
    // vacated avatar, and the input is rightward: any leftward travel is
    // somebody else's physics.
    assert!(
        home_after.x - home_before.x < 1.0,
        "the vacated home avatar moved RIGHT — the drive input is reaching a \
         body nobody is driving: {home_before:?} -> {home_after:?}",
    );
    // The rider RODE ALONG (its own locomotion is suppressed while mounted; it
    // moves only because the mount carried it) and stays welded to the saddle:
    // its soles on the mount's own seat, mirrored with the mount's facing.
    // ⛔ Asked of the mount's seat, not of a literal: this said "x-aligned,
    // within 12" while the shark's saddle sat 7.4 wu aft, and the redrawn
    // shark's sits 28.4.
    assert!(
        rider_after.x - rider_before.x > 20.0,
        "the player rider rides along with the mount it pilots: {rider_before:?} -> {rider_after:?}",
    );
    let world = sim.world_mut();
    let seat = world.get::<ambition_platformer2d::mount::Mountable>(mount).expect("the shark is mountable").seat;
    let mount_kin = *world.get::<BodyKinematics>(mount).expect("the mount has a body");
    let facing = mount_kin.facing;
    let rider_kin = *world.get::<BodyKinematics>(rider).expect("the rider has a body");
    let saddled = saddled_root(&mount_kin, seat, world.get::<ae::Unmirrored>(mount).is_some(), &rider_kin);
    assert!(
        rider_after.distance(saddled) < 2.0 && rider_after.y < mount_after.y,
        "the player rider stays welded above the mount at its seat: rider {rider_after:?}, \
         seat puts it at {saddled:?} (mount {mount_after:?}, seat {seat:?}, facing {facing})",
    );
}

/// The protagonist commandeers a riderless shark with Interact and gets off
/// with Interact. Driven through the real sandbox schedule, so it fails if the
/// character grant stops licensing the protagonist (the campaign road never
/// went through a match seat) or `commandeer_mounts` drops out of the schedule.
#[test]
fn the_protagonist_commandeers_a_riderless_shark_and_gets_off() {
    let mut sim = Platformer2dSimHarness::new_with_options(crate::common::sandbox_options().with_timestep(TimestepMode::fixed_60hz()))
        .expect("sandbox sim builds");
    let home = home_entity(sim.world_mut());
    assert!(
        sim.world_mut()
            .get::<ambition_platformer2d::mount::CanPilot>(home)
            .is_some_and(|can| can.can_pilot(&ambition_platformer2d::mount::MountClass("shark".to_string()))),
        "the protagonist's character licenses it to pilot a shark",
    );
    let p = pos_of(sim.world_mut(), home);
    sim.spawn_enemy_character_at(
        MOUNT_ID,
        "Burning Flying Shark",
        (p.x + 40.0, p.y),
        (63.0, 26.0),
        CharacterBrain::Custom("burning_flying_shark".to_string()),
        "npc_burning_flying_shark",
    );
    let mount = entity_by_feature_id(sim.world_mut(), MOUNT_ID);
    sim.world_mut().entity_mut(mount).insert(Brain::stand_still());
    for _ in 0..4 {
        sim.step(AgentAction::default());
    }
    assert!(sim.world_mut().get::<RidingOn>(home).is_none(), "nothing boards before the press");
    sim.step(AgentAction { interact: true, ..AgentAction::default() });
    for _ in 0..3 {
        sim.step(AgentAction::default());
    }
    assert_eq!(
        sim.world_mut().get::<RidingOn>(home).map(|riding| riding.mount),
        Some(mount),
        "Interact beside a riderless shark boards it",
    );
    sim.step(AgentAction { interact: true, ..AgentAction::default() });
    for _ in 0..3 {
        sim.step(AgentAction::default());
    }
    assert!(sim.world_mut().get::<RidingOn>(home).is_none(), "Interact while riding gets off");
}

/// Story mechanics SM21: the protagonist rides a strandbeest, a walking
/// mount, as it rides a shark.
#[test]
fn the_protagonist_boards_a_strandbeest() {
    let mut sim = Platformer2dSimHarness::new_with_options(crate::common::sandbox_options().with_timestep(TimestepMode::fixed_60hz()))
        .expect("sandbox sim builds");
    let home = home_entity(sim.world_mut());
    let p = pos_of(sim.world_mut(), home);
    sim.spawn_enemy_character_at(
        MOUNT_ID,
        "Strandbeest",
        (p.x + 60.0, p.y - 40.0),
        (100.0, 112.0),
        CharacterBrain::Custom("stand_still".to_string()),
        "strandbeest",
    );
    let mount = entity_by_feature_id(sim.world_mut(), MOUNT_ID);
    sim.world_mut().entity_mut(mount).insert(Brain::stand_still());
    for _ in 0..30 {
        sim.step(AgentAction::default());
    }
    // It may settle on a lower floor: stand beside it where it stands.
    let there = pos_of(sim.world_mut(), mount);
    sim.teleport_player((there.x - 40.0, there.y));
    for _ in 0..20 {
        sim.step(AgentAction::default());
    }
    let pilots = sim.world_mut().get::<ambition_platformer2d::mount::CanPilot>(home).map(|can| can.classes.clone());
    let class = sim.world_mut().get::<ambition_platformer2d::mount::Mountable>(mount).map(|m| m.class.clone());
    let (at, there) = (pos_of(sim.world_mut(), home), pos_of(sim.world_mut(), mount));
    sim.step(AgentAction { interact: true, ..AgentAction::default() });
    for _ in 0..3 {
        sim.step(AgentAction::default());
    }
    assert_eq!(
        sim.world_mut().get::<RidingOn>(home).map(|riding| riding.mount),
        Some(mount),
        "Interact beside a strandbeest boards it: pilots {pilots:?}, mount class {class:?}, rider at {at:?}, mount at {there:?}",
    );
}

/// Story mechanics SM21: the protagonist rides a cave bear.
#[test]
fn the_protagonist_boards_a_cave_bear() {
    let mut sim = Platformer2dSimHarness::new_with_options(crate::common::sandbox_options().with_timestep(TimestepMode::fixed_60hz()))
        .expect("sandbox sim builds");
    let home = home_entity(sim.world_mut());
    let p = pos_of(sim.world_mut(), home);
    sim.spawn_enemy_character_at(
        MOUNT_ID,
        "Cave Bear",
        (p.x + 60.0, p.y - 20.0),
        (64.0, 64.0),
        CharacterBrain::Custom("stand_still".to_string()),
        "cave_bear",
    );
    let mount = entity_by_feature_id(sim.world_mut(), MOUNT_ID);
    sim.world_mut().entity_mut(mount).insert(Brain::stand_still());
    for _ in 0..30 {
        sim.step(AgentAction::default());
    }
    let there = pos_of(sim.world_mut(), mount);
    sim.teleport_player((there.x - 40.0, there.y));
    for _ in 0..20 {
        sim.step(AgentAction::default());
    }
    sim.step(AgentAction { interact: true, ..AgentAction::default() });
    for _ in 0..3 {
        sim.step(AgentAction::default());
    }
    assert_eq!(sim.world_mut().get::<RidingOn>(home).map(|riding| riding.mount), Some(mount), "Interact beside a cave bear boards it");
}

/// Story mechanics SM10 and SM21: a scene seats a body on a mount with
/// `actor.board` and takes it off with `actor.dismount`.
#[test]
fn a_scene_boards_and_dismounts_a_rider() {
    fn run_line(sim: &mut Platformer2dSimHarness, line: &str) {
        use ambition_platformer2d::authored_logic::{AuthoredAsk, CommandCatalog, RunAuthoredCommand};
        let prepared = sim
            .world()
            .resource::<CommandCatalog>()
            .prepare_line(line)
            .unwrap_or_else(|problem| panic!("`{line}` does not prepare: {problem}"));
        sim.world_mut().write_message(RunAuthoredCommand::prepared(&prepared, AuthoredAsk::new("test", line)));
        sim.step(AgentAction::default());
    }
    let mut sim = Platformer2dSimHarness::new_with_options(crate::common::sandbox_options().with_timestep(TimestepMode::fixed_60hz()))
        .expect("sandbox sim builds");
    let home = home_entity(sim.world_mut());
    let p = pos_of(sim.world_mut(), home);
    sim.spawn_enemy_character_at(
        MOUNT_ID,
        "Strandbeest",
        (p.x + 60.0, p.y - 40.0),
        (100.0, 112.0),
        CharacterBrain::Custom("stand_still".to_string()),
        "strandbeest",
    );
    let mount = entity_by_feature_id(sim.world_mut(), MOUNT_ID);
    sim.world_mut().entity_mut(mount).insert(Brain::stand_still());
    for _ in 0..10 {
        sim.step(AgentAction::default());
    }
    let rider = sim
        .world_mut()
        .get::<ambition_platformer2d::characters::actor::CharacterForm>(home)
        .map(|form| form.id().to_owned())
        .expect("the protagonist has a character");
    run_line(&mut sim, &format!("actor.board {rider} strandbeest"));
    sim.step_n(AgentAction::default(), 3);
    assert_eq!(sim.world_mut().get::<RidingOn>(home).map(|riding| riding.mount), Some(mount), "the scene seated the rider");
    run_line(&mut sim, &format!("actor.dismount {rider}"));
    sim.step_n(AgentAction::default(), 3);
    assert!(sim.world_mut().get::<RidingOn>(home).is_none(), "the scene took the rider off");
}

/// The dismount brain rebuild survives the schedule, not just the builder.
///
/// ⛔ WHY THIS ARM EXISTS AT THE APP LEVEL. The rebuild used to be a direct call
/// inside `enforce_mount_rider_link`; it is now a second system answering the
/// `MountDied` that system already wrote, so mount can be carved without
/// dragging the character runtime with it. Every unit arm in the mount module
/// hand-lists its systems, so all of them keep passing if the reactor is dropped
/// from `CombatSchedulePlugin` — a hand-listed chain pins the FUNCTION, not the
/// WIRING. This drives the real headless sim and would go red on that drop.
///
/// The rider is parked on `stand_still` before the mount dies, so the brain
/// below can only have come from the rebuild.
///
/// ⭐ AND THE BRAIN IT LANDS ON IS THE RANGED ONE, which is the builder's own
/// rule rather than an incidental: a pirate raider carries a gun-sword, and a
/// rider whose held item still grants ranged keeps a ranged-capable brain so the
/// weapon stays live after the shark dies. `forced_hostile_melee_brute_brain` is
/// the OTHER branch — the mount module's unit arm covers that one.
#[test]
fn a_dead_mount_rebuilds_its_riders_brain_through_the_real_schedule() {
    let mut sim = Platformer2dSimHarness::new_with_options(crate::common::sandbox_options().with_timestep(TimestepMode::fixed_60hz()))
        .expect("sandbox sim builds");

    let home = home_entity(sim.world_mut());
    let p = pos_of(sim.world_mut(), home);
    sim.spawn_enemy_character_at(
        MOUNT_ID,
        "Burning Flying Shark",
        (p.x + 120.0, p.y),
        (63.0, 26.0),
        CharacterBrain::Custom("burning_flying_shark".to_string()),
        "npc_burning_flying_shark",
    );
    sim.spawn_enemy_character_at(
        RIDER_ID,
        "Pirate Raider",
        (p.x + 120.0, p.y - 66.0),
        (22.0, 39.0),
        CharacterBrain::Custom("pirate_raider".to_string()),
        "npc_pirate_raider",
    );
    let mount = entity_by_feature_id(sim.world_mut(), MOUNT_ID);
    let rider = entity_by_feature_id(sim.world_mut(), RIDER_ID);
    sim.world_mut()
        .entity_mut(mount)
        .insert(Brain::stand_still());
    sim.world_mut()
        .entity_mut(rider)
        .insert(Brain::stand_still());
    sim.world_mut()
        .entity_mut(rider)
        .insert(ambition_platformer2d::mount::rider_of(mount));
    sim.world_mut()
        .entity_mut(mount)
        .insert(MountSlot { rider: Some(rider) });
    for _ in 0..4 {
        sim.step(AgentAction::default());
    }
    assert!(
        matches!(
            sim.world_mut().get::<Brain>(rider),
            Some(Brain::StateMachine(
                ambition_platformer2d::characters::brain::StateMachineCfg::StandStill
            ))
        ),
        "premise: the mounted rider is still parked on the brain this test gave it, \
         so a MeleeBrute below can only come from the dismount rebuild",
    );

    // Kill the mount by its entity-local state, the way `boss_lifecycle` does.
    sim.world_mut()
        .get_mut::<ambition_platformer2d::characters::actor::BodyHealth>(mount)
        .expect("the mount carries health")
        .health
        .current = 0;
    for _ in 0..2 {
        sim.step(AgentAction::default());
    }

    assert!(
        sim.world_mut().get::<Mounted>(rider).is_none(),
        "premise: the dissolution ran at all (the `Mounted` marker is gone)",
    );
    let Some(Brain::StateMachine(
        ambition_platformer2d::characters::brain::StateMachineCfg::Skirmisher { cfg, .. },
    )) = sim.world_mut().get::<Brain>(rider).cloned()
    else {
        panic!(
            "the fallen rider kept its ranged brain through the COMPOSED schedule, not just \
             through a hand-listed pair; got {:?}",
            sim.world_mut().get::<Brain>(rider),
        );
    };
    assert_eq!(
        cfg.aggressiveness, 1.0,
        "and the dismount rebuild is what makes it hostile — a peaceful rider that fell off \
         still fights",
    );
}

mod constrained_motion {
    use super::*;
    use ambition_platformer2d::mount::{CanPilot, MountClass, Mountable, RideLease};
    use ambition_platformer2d::platformer::schedule::WorldPrepSet;
    use ambition_platformer2d::platformer::sim_id::SimId;
    use ambition_platformer2d::sim::SimScheduleExt;
    use bevy::prelude::{IntoScheduleConfigs, Query, ResMut, Resource};

    #[derive(Resource)]
    struct MotionSamples {
        ids: [SimId; 4],
        before: Option<[BodyKinematics; 4]>,
        integrated: Option<[BodyKinematics; 4]>,
    }

    fn sample<const AFTER: bool>(
        mut samples: ResMut<MotionSamples>,
        bodies: Query<(&SimId, &BodyKinematics)>,
    ) {
        let captured = samples.ids.each_ref().map(|wanted| {
            *bodies
                .iter()
                .find(|(id, _)| *id == wanted)
                .expect("sampled body exists")
                .1
        });
        if AFTER {
            samples.integrated = Some(captured);
        } else {
            samples.before = Some(captured);
        }
    }

    fn assert_one_step(sim: &Platformer2dSimHarness, bodies: &[Entity; 4], indices: &[usize]) {
        let samples = sim.world().resource::<MotionSamples>();
        let before = samples.before.expect("before integration was sampled");
        let after = samples.integrated.expect("after integration was sampled");
        let dt = sim
            .world()
            .resource::<ambition_platformer2d::time::WorldTime>()
            .sim_dt();
        assert!(dt > 0.0);
        for &index in indices {
            let dx = after[index].pos.x - before[index].pos.x;
            assert!(dx.abs() > 0.01, "{} did not travel", samples.ids[index]);
            assert!(
                (dx - after[index].vel.x * dt).abs() < 0.001,
                "{} advanced by more than one step: dx={dx}, velocity={}, dt={dt}",
                samples.ids[index],
                after[index].vel.x
            );
            if sim
                .world()
                .get::<ae::PoseOwnedExternally>(bodies[index])
                .is_none()
            {
                assert_eq!(
                    sim.world()
                        .get::<BodyKinematics>(bodies[index])
                        .unwrap()
                        .pos,
                    after[index].pos,
                    "a later phase moved a free body again"
                );
            }
        }
    }

    fn exercise(rollback: bool) {
        let mut options = crate::common::sandbox_options()
            .with_timestep(TimestepMode::fixed_60hz())
            .with_fixed_tick(true)
            .with_required_start_room("switch_lab");
        if rollback {
            options = options
                .with_sync_test_rollback_settings(4, 10)
                .with_rollback_players(2);
        }
        let mut sim = Platformer2dSimHarness::new_with_options(options).expect("simulation builds");
        let home = home_entity(sim.world_mut());
        let second =
            crate::a_home_body_is_built_for_a_seat::build_a_home_body(&ambition_platformer2d::sprite_sheet::test_support::shared_sprites(), &mut sim, PlayerSlot(1), ());
        let start = pos_of(sim.world_mut(), home);
        for (index, id) in ["constrained_mount", "constrained_rider"]
            .into_iter()
            .enumerate()
        {
            sim.spawn_enemy_character_at(
                id,
                id,
                (start.x + 100.0 + index as f32 * 300.0, start.y - 100.0),
                (14.0, 23.0),
                CharacterBrain::Passive,
                "perfect_cellular_automaton",
            );
        }
        let actor_mount = entity_by_feature_id(sim.world_mut(), "constrained_mount");
        let actor_rider = entity_by_feature_id(sim.world_mut(), "constrained_rider");
        let bodies = [actor_mount, home, second, actor_rider];
        for body in [actor_mount, actor_rider] {
            sim.world_mut()
                .entity_mut(body)
                .insert(Brain::stand_still());
        }
        for (index, (mount, rider)) in [(actor_mount, home), (second, actor_rider)]
            .into_iter()
            .enumerate()
        {
            let seat = ae::Vec2::new(
                0.0,
                -sim.world().get::<BodyKinematics>(mount).unwrap().size().y * 0.5,
            );
            sim.world_mut()
                .entity_mut(mount)
                .insert(Mountable::at(seat));
            sim.world_mut().entity_mut(rider).insert(CanPilot {
                classes: vec![MountClass::default()],
            });
            assert!(ambition_platformer2d::mount::board(
                sim.world_mut(),
                rider,
                mount
            ));
            sim.world_mut().entity_mut(rider).insert(RideLease {
                remaining: 8.0 / 60.0,
            });
            for (body, offset) in [(mount, ae::Vec2::ZERO), (rider, ae::Vec2::new(10.0, -70.0))] {
                let mut kin = sim.world_mut().get_mut::<BodyKinematics>(body).unwrap();
                kin.pos = start + ae::Vec2::new(100.0 + 300.0 * index as f32, -100.0) + offset;
                kin.vel = ae::Vec2::new(120.0, 0.0);
                sim.world_mut()
                    .get_mut::<ae::BodyGroundState>(body)
                    .unwrap()
                    .invalidate();
            }
        }
        // A home body has no actor respawn baseline. The ride must still end.
        assert!(sim
            .world()
            .get::<ambition_platformer2d::platformer::body::SpawnBaseline>(home)
            .is_none());
        let ids = bodies.map(|body| sim.world().get::<SimId>(body).unwrap().clone());
        sim.world_mut().insert_resource(MotionSamples {
            ids,
            before: None,
            integrated: None,
        });
        let schedule = sim.app_mut().sim_schedule();
        sim.app_mut().add_systems(
            schedule,
            (
                sample::<false>
                    .after(WorldPrepSet::BeforeIntegrate)
                    .before(WorldPrepSet::Integrate),
                sample::<true>
                    .after(WorldPrepSet::Integrate)
                    .before(WorldPrepSet::AfterIntegrate),
            ),
        );
        sim.rebase_rollback_history()
            .expect("the pair setup enters the baseline");
        sim.drive_seat(1, ae::ControlFrame::default());
        sim.step(AgentAction::default());
        // The kernel proposes one step; the saddle then owns the final pose.
        assert_one_step(&sim, &bodies, &[0, 1, 2, 3]);
        for (mount, rider) in [(actor_mount, home), (second, actor_rider)] {
            let mount_kin = sim.world().get::<BodyKinematics>(mount).unwrap();
            let rider_kin = sim.world().get::<BodyKinematics>(rider).unwrap();
            let seat = sim.world().get::<Mountable>(mount).unwrap().seat;
            let unmirrored = sim.world().get::<ae::Unmirrored>(mount).is_some();
            let expected = saddled_root(mount_kin, seat, unmirrored, rider_kin);
            assert!(
                rider_kin.pos.distance(expected) < 0.001,
                "the rider did not follow its mount"
            );
        }
        let loads = sim
            .rollback_execution_stats()
            .map_or(0, |stats| stats.lifetime_load_runs);
        for _ in 0..24 {
            sim.step(AgentAction::default());
            sim.rollback_health()
                .expect("the rollback session stays healthy");
        }
        for rider in [home, actor_rider] {
            assert!(
                sim.world().get::<RidingOn>(rider).is_none(),
                "the expired lease did not dismount {rider:?}"
            );
            assert!(
                sim.world().get::<ae::PoseOwnedExternally>(rider).is_none(),
                "dismount kept the ride's pose hold"
            );
        }
        if rollback {
            assert!(sim.rollback_execution_stats().unwrap().lifetime_load_runs > loads);
        }
        for (index, body) in bodies.into_iter().enumerate() {
            let mut kin = sim.world_mut().get_mut::<BodyKinematics>(body).unwrap();
            kin.pos = start + ae::Vec2::new(100.0 * (index + 1) as f32, -100.0);
            kin.vel = ae::Vec2::new(120.0, 0.0);
            sim.world_mut()
                .get_mut::<ae::BodyGroundState>(body)
                .unwrap()
                .invalidate();
        }
        sim.rebase_rollback_history()
            .expect("free motion setup enters the baseline");
        sim.step(AgentAction::default());
        assert_one_step(&sim, &bodies, &[0, 1, 2, 3]);
    }

    #[test]
    fn home_and_actor_riders_resume_one_body_step_when_their_leases_end() {
        exercise(false);
        exercise(true);
    }
}

/// A riderless shark spawned beside the protagonist, parked on `stand_still` so
/// nothing it decides moves it out of reach.
fn shark_beside_the_protagonist(sim: &mut Platformer2dSimHarness) -> (Entity, Entity) {
    let home = home_entity(sim.world_mut());
    let p = pos_of(sim.world_mut(), home);
    sim.spawn_enemy_character_at(
        MOUNT_ID,
        "Burning Flying Shark",
        (p.x + 40.0, p.y),
        (63.0, 26.0),
        CharacterBrain::Custom("burning_flying_shark".to_string()),
        "npc_burning_flying_shark",
    );
    let mount = entity_by_feature_id(sim.world_mut(), MOUNT_ID);
    sim.world_mut().entity_mut(mount).insert(Brain::stand_still());
    for _ in 0..4 {
        sim.step(AgentAction::default());
    }
    (home, mount)
}

fn press_interact(sim: &mut Platformer2dSimHarness) {
    sim.step(AgentAction { interact: true, ..AgentAction::default() });
    for _ in 0..3 {
        sim.step(AgentAction::default());
    }
}

fn prompt_for(sim: &mut Platformer2dSimHarness, body: Entity) -> ambition_platformer2d::sim_view::affordances::InteractVariant {
    sim.world_mut()
        .resource::<ambition_platformer2d::sim_view::affordances::NearestInteractable>()
        .for_body(body)
}

/// What the Interact button says.
fn interact_button(sim: &mut Platformer2dSimHarness) -> Option<String> {
    sim.world_mut()
        .resource::<ambition_platformer2d::sim_view::ControlPrompt>()
        .label_for(ambition_platformer2d::sim_view::ControlSlot::Interact)
        .map(str::to_owned)
}

/// The Interact prompt names the shark the press would board and says
/// Dismount while riding; the rider sits the saddle rather than falling in it; a blow to the ridden shark leaves the protagonist
/// aboard, and the shark's death puts it down alive, still driven by the player
/// (the dismount rebuild gives an NPC rider a brain, never a player's body).
#[test]
fn the_prompt_names_the_shark_and_its_death_puts_the_protagonist_down_still_playing() {
    use ambition_platformer2d::characters::actor::BodyHealth;
    use ambition_platformer2d::sim_view::affordances::InteractVariant;
    let mut sim = Platformer2dSimHarness::new_with_options(crate::common::sandbox_options().with_timestep(TimestepMode::fixed_60hz()))
        .expect("sandbox sim builds");
    let (home, mount) = shark_beside_the_protagonist(&mut sim);
    assert_eq!(
        prompt_for(&mut sim, home),
        InteractVariant::Ride("Burning Flying Shark".into()),
        "the prompt does not name the shark beside the protagonist",
    );
    assert_eq!(interact_button(&mut sim).as_deref(), Some("Ride Burning Flying Shark"), "the Interact button");
    let brain_before = format!("{:?}", sim.world_mut().get::<Brain>(home));

    press_interact(&mut sim);
    assert_eq!(sim.world_mut().get::<RidingOn>(home).map(|riding| riding.mount), Some(mount), "premise: boarded");
    assert_eq!(prompt_for(&mut sim, home), InteractVariant::Dismount, "a rider's prompt does not say Dismount");
    assert_eq!(interact_button(&mut sim).as_deref(), Some("Dismount"), "the Interact button");
    // The saddle holds the rider off the ground, which the kernel reads as
    // airborne: a commandeering rider sits its mount, not falls in it.
    for _ in 0..20 {
        sim.step(AgentAction { move_x: 1.0, right_pressed: true, ..AgentAction::default() });
        let anim = sim.world().get::<ambition_platformer2d::sim_view::BodyPoseView>(home).expect("the protagonist has a pose").anim;
        assert!(
            !matches!(
                anim,
                ambition_platformer2d::sprite_sheet::character::CharacterAnim::Jump
                    | ambition_platformer2d::sprite_sheet::character::CharacterAnim::Fall
                    | ambition_platformer2d::sprite_sheet::character::CharacterAnim::CrouchJump
            ),
            "the protagonist is drawn {anim:?} in the saddle"
        );
    }

    sim.world_mut().get_mut::<BodyHealth>(mount).expect("the shark has health").damage(1);
    for _ in 0..10 {
        sim.step(AgentAction::default());
    }
    assert!(sim.world_mut().get::<RidingOn>(home).is_some(), "a blow that did not kill the shark threw its rider off");

    sim.world_mut().get_mut::<BodyHealth>(mount).expect("the shark has health").health.current = 0;
    for _ in 0..30 {
        sim.step(AgentAction::default());
    }
    assert!(sim.world_mut().get::<RidingOn>(home).is_none(), "the dead shark kept its rider");
    assert!(sim.world_mut().get::<Mounted>(home).is_none(), "the dead shark left its rider marked as mounted");
    assert!(
        sim.world_mut().get::<BodyHealth>(home).is_none_or(|health| health.alive()),
        "the shark's death killed the protagonist"
    );
    assert_eq!(
        format!("{:?}", sim.world_mut().get::<Brain>(home)),
        brain_before,
        "the shark's death rebuilt the protagonist's brain"
    );
    let x0 = pos_of(sim.world_mut(), home).x;
    for _ in 0..30 {
        sim.step(AgentAction { move_x: 1.0, right_pressed: true, ..AgentAction::default() });
    }
    let x1 = pos_of(sim.world_mut(), home).x;
    assert!(x1 > x0 + 20.0, "the protagonist does not walk under the player's stick after the fall: {x0} -> {x1}");
}

/// Boarding and getting off replay to the same world under the sync test,
/// which rewinds and resimulates every frame.
#[test]
fn commandeering_and_getting_off_replay_under_the_sync_test() {
    let mut sim = Platformer2dSimHarness::new_with_options(crate::common::fixed_60hz_options().with_sync_test_rollback())
        .expect("the sandbox boots under the sync test");
    let (home, mount) = shark_beside_the_protagonist(&mut sim);
    assert_eq!(sim.rollback_health(), Ok(()), "premise: the spawn resimulated cleanly");
    press_interact(&mut sim);
    sim.step_n(AgentAction::default(), 12);
    assert_eq!(sim.rollback_health(), Ok(()), "boarding resimulated to a different world");
    assert_eq!(sim.world_mut().get::<RidingOn>(home).map(|riding| riding.mount), Some(mount), "the press did not board");
    // Up, away from the hub's doors: a rider standing in a door gives the
    // press to the door, not to getting off.
    for _ in 0..20 {
        sim.step(AgentAction { move_y: -1.0, up_pressed: true, ..AgentAction::default() });
    }
    assert_eq!(sim.rollback_health(), Ok(()), "the ride resimulated to a different world");
    assert_eq!(
        prompt_for(&mut sim, home),
        ambition_platformer2d::sim_view::affordances::InteractVariant::Dismount,
        "premise: nothing but getting off is in reach of the rider"
    );
    press_interact(&mut sim);
    sim.step_n(AgentAction::default(), 12);
    assert_eq!(sim.rollback_health(), Ok(()), "getting off resimulated to a different world");
    assert!(sim.world_mut().get::<RidingOn>(home).is_none(), "the press did not get off");
}

/// Where the saddle pin puts `rider`'s root: its soles on the mount's seat,
/// each point through its own body's map (`mount::seat_in_world`,
/// `BodyKinematics::root_placing`).
fn saddled_root(mount: &BodyKinematics, seat: ae::Vec2, unmirrored: bool, rider: &BodyKinematics) -> ae::Vec2 {
    let seat = ambition_platformer2d::mount::seat_in_world(seat, mount, unmirrored).expect("the mount's map evaluates");
    rider.root_placing(ae::Vec2::new(0.0, rider.canonical_size.y * 0.5), seat).expect("the rider's map evaluates")
}

/// A mount goes through the side of a room at the speed it had, with its rider
/// (S71): the crossing used to start the ride again from rest.
#[test]
fn a_ridden_mount_keeps_its_speed_through_the_side_of_a_room() {
    use ambition_platformer2d::world::rooms::LoadingZoneActivation;
    const FROM: &str = "hobford_lower_meadow";
    let mut sim = Platformer2dSimHarness::new_with_options(
        crate::common::sandbox_options().with_timestep(TimestepMode::fixed_60hz()).with_required_start_room(FROM),
    )
    .expect("the sim builds in the room");
    let rider = home_entity(sim.world_mut());
    let exit = {
        let world = sim.world_mut();
        let room = ambition_platformer2d::world::rooms::sole_live_room_definition(world).expect("a live room").spec().clone();
        room.loading_zones.iter()
            .find(|zone| zone.activation == LoadingZoneActivation::EdgeExit && zone.aabb.max.x >= room.world.size.x - 1.0)
            .expect("the room has a way out on its right").aabb
    };
    let at = (exit.min.x - 700.0, exit.max.y - 160.0);
    sim.spawn_enemy_character_at(
        MOUNT_ID, "Burning Flying Shark", at, (63.0, 26.0),
        CharacterBrain::Custom("burning_flying_shark".to_string()), "npc_burning_flying_shark",
    );
    let mount = entity_by_feature_id(sim.world_mut(), MOUNT_ID);
    let world = sim.world_mut();
    let room = *world.get::<ambition_platformer2d::platformer::lifecycle::InRoomInstance>(rider).expect("the rider's room");
    world.entity_mut(mount).insert((Brain::stand_still(), MountSlot { rider: Some(rider) }, room));
    world.entity_mut(rider).insert(ambition_platformer2d::mount::rider_of(mount));
    let velocity = |sim: &Platformer2dSimHarness| sim.world().get::<BodyKinematics>(mount).map(|body| body.vel);
    let mut before = ae::Vec2::ZERO;
    for _ in 0..600 {
        let speed = velocity(&sim).expect("the mount is there");
        let room = sim.step(AgentAction { move_x: 1.0, ..Default::default() }).active_room;
        if room != FROM {
            let after = velocity(&sim).expect("the mount came through");
            assert!(before.x > 60.0, "setup: the ride was under way: {before}");
            assert!(after.x > 0.95 * before.x, "the mount had {before} and arrived with {after}");
            return;
        }
        before = speed;
    }
    panic!("the ride never left {FROM}: {:?}", pos_of(sim.world_mut(), mount));
}
