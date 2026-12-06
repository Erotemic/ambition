use std::collections::BTreeMap;
use std::sync::Arc;

use ambition_characters::actor::body_rig::{
    BodyRigDefinition, JointPose, RigAttachment, RigClip, RigJoint, HAND_NEAR,
};

use super::*;

fn pose(x: f32, y: f32) -> JointPose {
    JointPose {
        translation: (x, y),
        rotation: 0.0,
        scale: (1.0, 1.0),
    }
}

/// One arm joint whose hand is at a different height in every clip, so the
/// clip a body resolves can be read off its hand.
fn rig() -> Arc<PreparedBodyRig> {
    let clip = |ys: &[f32], looping: bool| RigClip {
        looping,
        frame_duration_s: 0.1,
        frames: ys.iter().map(|&y| vec![pose(0.0, y)]).collect(),
    };
    Arc::new(
        BodyRigDefinition {
            joints: vec![RigJoint {
                name: "arm".to_string(),
                parent: None,
            }],
            attachments: vec![RigAttachment {
                name: HAND_NEAR.to_string(),
                joint: "arm".to_string(),
                offset: (3.0, 0.0),
            }],
            hurt_parts: Vec::new(),
            clips: BTreeMap::from([
                ("idle".to_string(), clip(&[-10.0, -11.0], true)),
                ("jump".to_string(), clip(&[-20.0], false)),
                ("slash".to_string(), clip(&[-30.0, -31.0, -32.0], false)),
                ("walk".to_string(), clip(&[-40.0, -41.0, -42.0], true)),
            ]),
        }
        .prepare()
        .expect("valid rig"),
    )
}

fn binding(clip: &str) -> ambition_entity_catalog::ClipBinding {
    ambition_entity_catalog::ClipBinding {
        clip: clip.to_string(),
        fallbacks: Vec::new(),
    }
}

#[test]
fn a_playing_move_outranks_the_body_pose_and_is_slaved_to_its_progress() {
    let rig = rig();
    let slash = binding("slash");
    assert_eq!(
        select_rig_frame(&rig, Some((&slash, 0.5)), Some(("airborne", 0.0)), None),
        Some(("slash", 1))
    );
    // A move whose clip the rig does not have falls through to the pose.
    let taunt = binding("taunt");
    assert_eq!(
        select_rig_frame(&rig, Some((&taunt, 0.5)), Some(("airborne", 0.0)), None),
        Some(("jump", 0))
    );
    // A pose whose clip the rig does not have falls back to idle, on its clock.
    assert_eq!(select_rig_frame(&rig, None, Some(("crouch", 0.15)), None), Some(("idle", 1)));
}

/// The gait picks the clip of a body in the idle pose, on the gait clock. Any
/// other pose outranks the gait.
#[test]
fn a_walking_body_resolves_its_walk_clip_on_the_gait_clock() {
    let rig = rig();
    let walking = Some((Gait::Walking, 0.25));
    assert_eq!(select_rig_frame(&rig, None, Some(("idle", 9.0)), walking), Some(("walk", 2)));
    // A walk loops: 0.35 s is the fourth step of a three-frame clip.
    assert_eq!(
        select_rig_frame(&rig, None, Some(("idle", 0.0)), Some((Gait::Walking, 0.35))),
        Some(("walk", 0))
    );
    assert_eq!(select_rig_frame(&rig, None, Some(("idle", 0.0)), Some((Gait::Running, 0.0))), Some(("walk", 0)), "no run clip: walk");
    assert_eq!(select_rig_frame(&rig, None, Some(("idle", 0.15)), Some((Gait::Standing, 0.0))), Some(("idle", 0)), "standing reads the gait clock");
    assert_eq!(select_rig_frame(&rig, None, Some(("airborne", 0.0)), walking), Some(("jump", 0)), "the pose outranks the gait");
}

#[test]
fn the_gait_rule_reads_speed_running_and_skidding() {
    use crate::hurtbox_resolution::{grounded_gait, STANDING_BELOW};
    assert_eq!(grounded_gait(7.0, false, false, STANDING_BELOW), Gait::Standing);
    assert_eq!(grounded_gait(11.0, false, false, STANDING_BELOW), Gait::Walking);
    assert_eq!(grounded_gait(200.0, true, false, STANDING_BELOW), Gait::Running);
    assert_eq!(grounded_gait(0.0, false, true, STANDING_BELOW), Gait::Skidding);
}

/// Review of the gait (2026-09-30): the gait is a body fact. Two bodies with
/// the same kinematics and motion facts, at a speed (11) inside the player
/// sprite's dead band, differ only by a `PlayerBlinkCameraState`. They must
/// have the same gait and the same rig pose, because the pose places the hurt
/// geometry and the attachments.
#[test]
fn a_camera_state_does_not_change_a_bodys_gait_or_rig_pose() {
    use ambition_platformer2d_core::{BodyGroundState, BodyKinematics, BodyMotionFacts};
    let mut app = App::new();
    app.insert_resource(ambition_time::WorldTime::new(1.0 / 60.0, 1.0 / 60.0));
    app.add_systems(
        Update,
        (crate::hurtbox_resolution::advance_body_pose_clocks, resolve_body_rig_poses).chain(),
    );
    let body = || {
        (
            BodyRig(rig()),
            BodyRigPose::default(),
            BodyPoseClock::default(),
            ambition_characters::actor::BodyCombat::default(),
            BodyGroundState {
                on_ground: true,
                ..Default::default()
            },
            BodyKinematics { material: Default::default(),
                pos: Vec2::ZERO,
                vel: Vec2::new(11.0, 0.0),
                canonical_size: Vec2::new(12.0, 16.0),
                facing: 1.0,
            },
            BodyMotionFacts::default(),
        )
    };
    let actor = app.world_mut().spawn(body()).id();
    let player = app
        .world_mut()
        .spawn((
            body(),
            ambition_platformer2d_shared_tangle::camera_ease::PlayerBlinkCameraState::default(),
        ))
        .id();
    for _ in 0..3 {
        app.update();
    }
    let seen = |entity: Entity| {
        let world = app.world();
        let pose = world.get::<BodyRigPose>(entity).unwrap();
        (
            world.get::<BodyPoseClock>(entity).unwrap().gait,
            pose.clip.clone(),
            pose.frame,
            hand(&app, entity),
        )
    };
    assert_eq!(seen(player), seen(actor), "the camera state changed the gait or the rig pose");
    assert_eq!(seen(actor).0, Gait::Walking, "control: speed 11 is a walk");
}

/// Gait clocks use body-relative speeds for the rig, independent of scale.
#[test]
fn body_pose_gait_is_invariant_under_body_scaling() {
    use ambition_platformer2d_core::{BodyGroundState, BodyKinematics, BodyMotionFacts};
    let mut app = App::new();
    app.insert_resource(ambition_time::WorldTime::new(1.0 / 60.0, 1.0 / 60.0));
    app.add_systems(Update, crate::hurtbox_resolution::advance_body_pose_clocks);
    let mut cases = Vec::new();
    for scale in [1.0, 1.0 / 4096.0, 8.0] {
        for (speed, running, skidding, expected) in [
            (0.0, false, false, Gait::Standing),
            (7.0, false, false, Gait::Standing),
            (11.0, false, false, Gait::Walking),
            (200.0, true, false, Gait::Running),
            (0.0, false, true, Gait::Skidding),
        ] {
            let body = app.world_mut().spawn((
                BodyPoseClock::default(),
                ambition_characters::actor::BodyCombat::default(),
                BodyGroundState { on_ground: true, ..Default::default() },
                BodyKinematics {
                    material: ambition_platformer2d_core::frame::BodyMaterial::new(scale, bevy::math::Mat2::IDENTITY).unwrap(),
                    vel: Vec2::new(speed * scale, 0.0),
                    ..Default::default()
                },
                BodyMotionFacts { running, skidding, ..Default::default() },
            )).id();
            cases.push((body, scale, speed, expected));
        }
    }
    app.update();
    for (body, scale, speed, expected) in cases {
        let clock = app.world().get::<BodyPoseClock>(body).unwrap();
        assert_eq!(clock.gait, expected, "scale {scale}, speed {speed}");
    }
}

fn app_with_body(clock: BodyPoseClock) -> (App, Entity) {
    let mut app = App::new();
    app.add_systems(Update, resolve_body_rig_poses);
    let body = app
        .world_mut()
        .spawn((BodyRig(rig()), clock, BodyRigPose::default()))
        .id();
    (app, body)
}

fn hand(app: &App, body: Entity) -> Vec2 {
    let world = app.world();
    let pose = world.get::<BodyRigPose>(body).unwrap();
    pose.attachment(&world.get::<BodyRig>(body).unwrap().0, HAND_NEAR)
        .expect("resolved hand")
}

#[test]
fn a_headless_body_resolves_its_hand_from_the_pose_clock() {
    let (mut app, body) = app_with_body(BodyPoseClock::new("airborne", 0.0));
    app.update();
    assert_eq!(hand(&app, body), Vec2::new(3.0, -20.0));
    app.world_mut().get_mut::<BodyPoseClock>(body).unwrap().pose = "idle".to_string();
    // In the idle pose the gait clock times the clip: idle starts again when
    // the body stops walking, as the sprite's Idle row does.
    app.world_mut().get_mut::<BodyPoseClock>(body).unwrap().gait_elapsed_s = 0.1;
    app.update();
    assert_eq!(hand(&app, body), Vec2::new(3.0, -11.0));
}

#[test]
fn a_discarded_pose_is_rebuilt_identically_from_the_same_clocks() {
    // A rollback restore brings back the clocks and drops derived state. One
    // resolver pass must rebuild the pose exactly.
    let mut clock = BodyPoseClock::new("idle", 0.1);
    clock.gait = Gait::Walking;
    clock.gait_elapsed_s = 0.2;
    let (mut app, body) = app_with_body(clock);
    app.update();
    let resolved = app.world().get::<BodyRigPose>(body).unwrap().clone();
    *app.world_mut().get_mut::<BodyRigPose>(body).unwrap() = BodyRigPose::default();
    app.update();
    assert_eq!(app.world().get::<BodyRigPose>(body).unwrap(), &resolved);
}

#[test]
fn a_body_facing_left_mirrors_its_rig_about_its_feet() {
    let down = Vec2::Y;
    let hand = Vec2::new(3.0, -20.0);
    assert_eq!(BodyRigPose::to_body(hand, 1.0, down), Vec2::new(3.0, -20.0));
    assert_eq!(BodyRigPose::to_body(hand, -1.0, down), Vec2::new(-3.0, -20.0));
    // Under reversed gravity the head side of the rig points toward -down.
    assert_eq!(BodyRigPose::to_body(hand, 1.0, -down).y, 20.0);
}

#[test]
fn hurt_volumes_are_placed_from_the_feet_as_bounds_of_their_parts() {
    use ambition_characters::actor::body_rig::{RigHurtPart, RigShape};
    let mut definition = BodyRigDefinition {
        joints: vec![RigJoint {
            name: "arm".to_string(),
            parent: None,
        }],
        attachments: Vec::new(),
        hurt_parts: vec![RigHurtPart {
            name: "fist".to_string(),
            joint: "arm".to_string(),
            shape: RigShape::Circle {
                center: (0.0, 0.0),
                radius: 2.0,
            },
        }],
        clips: BTreeMap::from([(
            "idle".to_string(),
            RigClip {
                looping: true,
                frame_duration_s: 0.1,
                frames: vec![vec![pose(4.0, -10.0)]],
            },
        )]),
    };
    let rig = Arc::new(definition.clone().prepare().unwrap());
    let rig_pose = BodyRigPose::default();
    assert_eq!(rig_pose.hurt_volumes(&rig, Vec2::new(0.0, 8.0)), None, "an unresolved pose has no hurt shape");
    let rig_pose = BodyRigPose::solved(&rig, "idle", 0);
    let volumes = rig_pose.hurt_volumes(&rig, Vec2::new(0.0, 8.0)).expect("one part");
    // The fist is 10 above the feet, and the feet are 8 below the centre.
    assert_eq!(
        volumes[0].shape,
        ambition_entity_catalog::VolumeShape::Rect {
            offset: (4.0, -2.0),
            half_extents: (2.0, 2.0),
        }
    );
    definition.hurt_parts.clear();
    let bare = definition.prepare().unwrap();
    assert_eq!(rig_pose.hurt_volumes(&bare, Vec2::new(0.0, 8.0)), None);
}

/// ⭐ A2: a pose is the pose OF ITS RIG. A rig replaced in use with the same
/// clip and frame names is solved again, so its points are the new rig's;
/// and a pose of the old rig is not read as one of the new rig.
#[test]
fn a_replaced_rig_is_solved_again_and_an_old_pose_is_not_its_pose() {
    let (mut app, body) = app_with_body(BodyPoseClock::new("airborne", 0.0));
    app.update();
    assert_eq!(hand(&app, body), Vec2::new(3.0, -20.0), "control: the first rig's hand");
    let old = app.world().get::<BodyRigPose>(body).unwrap().clone();

    // The same clip and frame, the hand drawn further out.
    let farther = Arc::new(
        BodyRigDefinition {
            joints: vec![RigJoint { name: "arm".to_string(), parent: None }],
            attachments: vec![RigAttachment { name: HAND_NEAR.to_string(), joint: "arm".to_string(), offset: (7.0, 0.0) }],
            hurt_parts: Vec::new(),
            clips: BTreeMap::from([("jump".to_string(), RigClip { looping: false, frame_duration_s: 0.1, frames: vec![vec![pose(0.0, -20.0)]] })]),
        }
        .prepare()
        .expect("valid rig"),
    );
    assert!(!old.resolved_for(&farther), "a pose of the old rig read as a pose of the new one");
    assert_eq!(old.attachment(&farther, HAND_NEAR), None, "the old pose gave the new rig a point");
    app.world_mut().get_mut::<BodyRig>(body).unwrap().0 = farther;
    app.update();
    assert_eq!(hand(&app, body), Vec2::new(7.0, -20.0), "the new rig's hand, solved again");
}

/// ⭐ A RESTORE THROUGH A RIG REPLACEMENT. The pose is rollback-derived: a
/// restore brings the body's rig back and either leaves whatever pose the
/// resolver last wrote (a body that lived through the restore) or no pose at
/// all (a body the restore builds again). Either way a body restored to its
/// first rig after wearing a second is solved again from the first rig, so a
/// resimulated tick reads the restored rig's points and never the replaced
/// rig's.
#[test]
fn a_restore_to_the_first_rig_is_solved_from_it_whatever_pose_it_left() {
    let (mut app, body) = app_with_body(BodyPoseClock::new("airborne", 0.0));
    app.update();
    let first = app.world().get::<BodyRig>(body).unwrap().0.clone();
    assert_eq!(hand(&app, body), Vec2::new(3.0, -20.0), "control: the first rig's hand");

    let farther = Arc::new(
        BodyRigDefinition {
            joints: vec![RigJoint { name: "arm".to_string(), parent: None }],
            attachments: vec![RigAttachment { name: HAND_NEAR.to_string(), joint: "arm".to_string(), offset: (7.0, 0.0) }],
            hurt_parts: Vec::new(),
            clips: BTreeMap::from([("jump".to_string(), RigClip { looping: false, frame_duration_s: 0.1, frames: vec![vec![pose(0.0, -20.0)]] })]),
        }
        .prepare()
        .expect("valid rig"),
    );
    app.world_mut().get_mut::<BodyRig>(body).unwrap().0 = farther.clone();
    app.update();
    assert_eq!(hand(&app, body), Vec2::new(7.0, -20.0), "setup: the second rig's hand");

    // A restore that leaves the second rig's pose standing.
    app.world_mut().get_mut::<BodyRig>(body).unwrap().0 = first.clone();
    assert!(
        !app.world().get::<BodyRigPose>(body).unwrap().resolved_for(&first),
        "the second rig's pose read as a pose of the restored rig"
    );
    app.update();
    assert_eq!(hand(&app, body), Vec2::new(3.0, -20.0), "a restore that kept the pose: the restored rig's hand");

    // From the second rig again.
    app.world_mut().get_mut::<BodyRig>(body).unwrap().0 = farther;
    app.update();
    assert_eq!(hand(&app, body), Vec2::new(7.0, -20.0), "setup: the second rig's hand again");
    // A body the restore builds again: its rig comes back, its pose does not.
    app.world_mut().entity_mut(body).remove::<(BodyRig, BodyRigPose)>();
    app.world_mut().entity_mut(body).insert(BodyRig(first.clone()));
    app.update();
    assert_eq!(hand(&app, body), Vec2::new(3.0, -20.0), "a restore that dropped the pose: the restored rig's hand");
}
