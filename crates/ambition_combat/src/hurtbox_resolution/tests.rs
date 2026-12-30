//! §7.11 runtime: the selection order, and the headless prohibition.

use super::*;
use ambition_entity_catalog::{HurtboxKeyframe, HurtboxTimeline, VolumeShape};
use std::collections::BTreeMap;

#[test]
fn the_gait_clock_advances_with_travel_and_carries_phase_between_rows() {
    let mut clock = BodyPoseClock {
        gait_cycles: GaitCycles {
            tuning: Default::default(),
            walk: Some(GaitCycle { distance_px: 40.0, duration_s: 0.5, guessed: false }),
            run: Some(GaitCycle { distance_px: 80.0, duration_s: 0.25, guessed: false }),
            sprint: None,
            frame_height: 64.0,
            body_height: 0.0,
        },
        ..BodyPoseClock::default()
    };
    clock.advance_gait(Gait::Walking, 5.0, Some(0.5), 0.01);
    assert_eq!(clock.distance_gait(), Some(("walk", 0.125)));
    clock.advance_gait(Gait::Running, 0.0, Some(0.5), 0.8);
    assert_eq!(clock.distance_gait(), Some(("run", 0.0625)));
    clock.advance_gait(Gait::Running, -10.0, Some(0.5), 0.01);
    assert_eq!(clock.distance_gait(), Some(("run", 0.0)));
}

/// The cycles that the legs of a body 80 px high make in a second at `speed` px/s, and
/// the row it is drawn in.
fn legs(walk: GaitCycle, faster: Option<(GaitCycle, GaitCycle)>, speed: f32) -> (f32, &'static str) {
    const DT: f32 = 1.0 / 60.0;
    let cycles = GaitCycles {
        tuning: Default::default(),
        walk: Some(walk), run: faster.map(|gaits| gaits.0), sprint: faster.map(|gaits| gaits.1), frame_height: 240.0, body_height: 200.0,
    };
    let mut clock = BodyPoseClock { gait_cycles: cycles, ..BodyPoseClock::default() };
    let (scale, mut turns, mut before) = (Some(0.4), 0.0, 0.0);
    for _ in 0..60 {
        let gait = cycles.hurried(Gait::Walking, clock.gait, speed, scale);
        clock.advance_gait(gait, speed * DT, scale, DT);
        let phase = clock.gait_elapsed_s / cycles.cycle(gait).unwrap().1.duration_s;
        turns += (phase - before).rem_euclid(1.0);
        before = phase;
    }
    (turns, clock.distance_gait().unwrap().0)
}

#[test]
fn legs_go_with_the_ground_and_do_not_whirl() {
    let walk = GaitCycle { distance_px: 100.0, duration_s: 0.8, guessed: false };
    let run = GaitCycle { distance_px: 200.0, duration_s: 0.6, guessed: false };
    let faster = Some((run, GaitCycle { distance_px: 300.0, ..run }));
    // A stride is 40 px of the world: at 40 px/s it is one cycle in a second.
    let (turns, row) = legs(walk, None, 40.0);
    assert!((turns - 1.0).abs() < 0.05 && row == "walk", "{turns}");
    // It takes no more steps than legs can, however fast it goes.
    let (turns, row) = legs(walk, None, 300.0);
    assert!((turns - GaitTuning::default().walk).abs() < 0.05 && row == "walk", "{turns}");
    // One who can run does so then.
    let (turns, row) = legs(walk, faster, 120.0);
    assert!((turns - 1.5).abs() < 0.1 && row == "run", "{turns}");
    assert_eq!(legs(walk, faster, 60.0).1, "walk");
    // One who has to catch up sprints.
    let (turns, row) = legs(walk, faster, 300.0);
    assert!((turns - GaitTuning::default().sprint).abs() < 0.1 && row == "sprint", "{turns} {row}");
}

#[test]
fn a_walk_with_no_stated_travel_stops_and_uses_the_same_cadence_limit() {
    let walk = GaitCycle { distance_px: GaitTuning::default().walk_stride * 200.0, duration_s: 0.8, guessed: true };
    let own = 1.0 / 0.8;
    assert_eq!(legs(walk, None, 0.0).0, 0.0);
    assert!((legs(walk, None, 300.0).0 - GaitTuning::default().walk).abs() < 0.05);
    assert!((legs(walk, None, 48.0).0 - 0.75).abs() < 0.05);
    assert!((legs(walk, None, 5.0).0 - own * GaitTuning::default().slowest_fraction).abs() < 0.05);
}

#[test]
fn a_body_that_runs_is_drawn_in_its_run_when_the_art_states_no_travel() {
    use ambition_characters::actor::landmarks::{BodyLandmarkTable, LandmarkClip};
    let clip = |name: &str| {
        let frames = vec![Default::default(); 8];
        (name.to_string(), LandmarkClip { looping: true, frame_duration_s: 0.08, gait_cycle_px: None, frames })
    };
    let table = BodyLandmarkTable { clips: [clip("walk"), clip("run")].into_iter().collect(), frame_height: 256.0, ..Default::default() };
    let mut clock = BodyPoseClock { gait_cycles: GaitCycles::from_landmarks(&table, Some(91.0)), ..BodyPoseClock::default() };
    clock.advance_gait(Gait::Running, 200.0 / 60.0, Some(0.5), 1.0 / 60.0);
    assert_eq!(clock.distance_gait().unwrap().0, "run");
    clock.advance_gait(Gait::Walking, 1.0, Some(0.5), 1.0 / 60.0);
    assert_eq!(clock.distance_gait().unwrap().0, "walk");
}

#[test]
fn a_body_with_a_very_short_stride_walks_at_the_speed_of_a_walk() {
    let walk = GaitCycle { distance_px: 40.0, duration_s: 0.8, guessed: false };
    let faster = Some((GaitCycle { distance_px: 100.0, ..walk }, GaitCycle { distance_px: 120.0, ..walk }));
    assert_eq!(legs(walk, faster, 80.0).1, "walk");
    assert_ne!(legs(walk, faster, 130.0).1, "walk");
}

#[test]
fn the_legs_of_a_mirrored_body_go_forward() {
    use ambition_platformer2d_core::{frame::BodyMaterial, BodyKinematics, Vec2};
    let mirror = bevy::math::Mat2::from_cols(-Vec2::X, Vec2::Y);
    let over = bevy::math::Mat2::from_cols(-Vec2::X, -Vec2::Y);
    let body = |turn, facing| BodyKinematics {
        material: BodyMaterial::new(1.0, turn).unwrap(), facing, ..BodyKinematics::default()
    };
    // Each looks to the right of the world and goes there.
    assert_eq!(travel_forward(5.0, &body(bevy::math::Mat2::IDENTITY, 1.0), Vec2::X), 5.0);
    assert_eq!(travel_forward(5.0, &body(mirror, -1.0), Vec2::X), 5.0);
    // On a ceiling, the side axis turns with the body.
    assert_eq!(travel_forward(5.0, &body(over, 1.0), -Vec2::X), 5.0);
    // One who is pushed back steps back, mirrored or not.
    assert_eq!(travel_forward(-5.0, &body(mirror, -1.0), Vec2::X), -5.0);
}

fn boxes(half_w: f32, half_h: f32) -> Vec<HurtboxVolume> {
    vec![HurtboxVolume {
        shape: VolumeShape::Rect {
            offset: (0.0, 0.0),
            half_extents: (half_w, half_h),
        },
        defense: Default::default(),
    }]
}

fn timeline(frames: &[(f32, f32)]) -> HurtboxTimeline {
    HurtboxTimeline {
        keyframes: frames
            .iter()
            .map(|(at_s, half_h)| HurtboxKeyframe {
                at_s: *at_s,
                volumes: boxes(6.0, *half_h),
            })
            .collect(),
    }
}

fn half_height(resolved: &ResolvedHurtboxes) -> f32 {
    match resolved.volumes.first().expect("one volume").shape {
        VolumeShape::Rect { half_extents, .. } => half_extents.1,
        VolumeShape::Circle { radius, .. } => radius,
    }
}

/// A doc with all three sources authored, each a distinguishable height.
fn full_doc() -> HurtboxDoc {
    HurtboxDoc {
        default: Some(timeline(&[(0.0, 10.0)])),
        poses: BTreeMap::from([
            (POSE_HITSTUN.to_string(), timeline(&[(0.0, 20.0)])),
            (POSE_AIRBORNE.to_string(), timeline(&[(0.0, 30.0)])),
        ]),
        moves: BTreeMap::from([(
            "swat".to_string(),
            // A timeline, not a single box: the move's silhouette CHANGES.
            timeline(&[(0.0, 40.0), (0.2, 50.0)]),
        )]),
    }
}

/// The §4.11 precedence, and which source won.
#[test]
fn hurtbox_selection_prefers_move_override_then_pose_profile() {
    let doc = full_doc();

    // A move is active AND the body is in hitstun: the move override wins.
    let during_move = resolve_hurtboxes(&doc, Some(("swat", 0.05)), Some((POSE_HITSTUN, 0.5)));
    assert_eq!(during_move.source, HurtboxSelection::MoveOverride);
    assert_eq!(half_height(&during_move), 40.0);

    // No move: the pose profile answers.
    let hitstun = resolve_hurtboxes(&doc, None, Some((POSE_HITSTUN, 0.5)));
    assert_eq!(hitstun.source, HurtboxSelection::PoseProfile);
    assert_eq!(half_height(&hitstun), 20.0);

    // A pose with no authored profile falls through to the default, rather than
    // to nothing — an unauthored pose must not make a body invulnerable.
    let unauthored_pose = resolve_hurtboxes(&doc, None, Some(("crouch", 0.1)));
    assert_eq!(unauthored_pose.source, HurtboxSelection::Default);
    assert_eq!(half_height(&unauthored_pose), 10.0);

    // A MOVE with no authored override also falls through, and lands on the pose
    // rather than skipping straight to default.
    let unauthored_move =
        resolve_hurtboxes(&doc, Some(("uppercut", 0.1)), Some((POSE_AIRBORNE, 0.0)));
    assert_eq!(unauthored_move.source, HurtboxSelection::PoseProfile);
    assert_eq!(half_height(&unauthored_move), 30.0);
}

/// The move timeline is sampled on the MOVE clock, piecewise-constant.
#[test]
fn a_move_override_is_sampled_on_the_move_clock() {
    let doc = full_doc();
    for (t, expected) in [(0.0, 40.0), (0.19, 40.0), (0.2, 50.0), (5.0, 50.0)] {
        let resolved = resolve_hurtboxes(&doc, Some(("swat", t)), None);
        assert_eq!(
            half_height(&resolved),
            expected,
            "move clock {t}s must select the keyframe at or before it"
        );
    }
    // A tiny numerical underflow at state entry must not select a different
    // profile, so negative clamps to the first keyframe.
    assert_eq!(
        half_height(&resolve_hurtboxes(&doc, Some(("swat", -0.0001)), None)),
        40.0
    );
}

/// The prohibition, asserted. (§4.11)
///
/// The resolver is a pure function of an authored doc plus two clocks. There is no
/// asset, no `AssetServer`, no texture, no animator, and no renderer anywhere in
/// its inputs — `ambition_platformer2d_actor` cannot even name `ambition_render` — so a
/// headless rollout and a windowed playtest compute the same volumes by
/// construction rather than by care.
///
/// Hurtboxes do not get to repeat it.
#[test]
fn hurtboxes_exist_headless_without_a_decoded_sheet() {
    let doc = full_doc();
    // No App, no plugins, no assets, no window — and a full answer.
    let resolved = resolve_hurtboxes(&doc, Some(("swat", 0.25)), Some((POSE_AIRBORNE, 0.0)));
    assert_eq!(resolved.source, HurtboxSelection::MoveOverride);
    assert_eq!(half_height(&resolved), 50.0);
    assert_eq!(resolved.volumes.len(), 1);

    // And through the real ECS system, in an App with a MinimalPlugins-free world:
    // still no asset pipeline of any kind.
    let mut app = App::new();
    app.add_systems(Update, resolve_body_hurtboxes);
    let body = app
        .world_mut()
        .spawn((AuthoredHurtboxes(doc), ResolvedHurtboxes::default()))
        .id();
    app.update();
    let resolved = app
        .world()
        .get::<ResolvedHurtboxes>(body)
        .expect("resolved");
    assert_eq!(
        resolved.source,
        HurtboxSelection::Default,
        "no move and no pose clock: the authored default answers, headless"
    );
    assert_eq!(half_height(resolved), 10.0);
}

/// Multiple volumes per keyframe work from day one, even though early content
/// authors one rectangle — retrofitting this later means touching every character.
#[test]
fn a_keyframe_may_carry_several_volumes() {
    let doc = HurtboxDoc {
        default: Some(HurtboxTimeline {
            keyframes: vec![HurtboxKeyframe {
                at_s: 0.0,
                volumes: vec![
                    HurtboxVolume {
                        shape: VolumeShape::Rect {
                            offset: (0.0, -8.0),
                            half_extents: (5.0, 8.0),
                        },
                        defense: Default::default(),
                    },
                    // A circle beside a rect: both shapes, one body.
                    HurtboxVolume {
                        shape: VolumeShape::Circle {
                            offset: (0.0, 6.0),
                            radius: 5.0,
                        },
                        defense: Default::default(),
                    },
                ],
            }],
        }),
        poses: BTreeMap::new(),
        moves: BTreeMap::new(),
    };
    let resolved = resolve_hurtboxes(&doc, None, None);
    assert_eq!(resolved.volumes.len(), 2);
}

/// An UNAUTHORED body is distinguishable from one that authored no volumes.
///
/// The first keeps its sprite-derived compatibility box; the second would be
/// invulnerable. Collapsing them is how a body silently stops being hittable.
#[test]
fn unauthored_is_not_the_same_as_authored_empty() {
    let nothing = resolve_hurtboxes(&HurtboxDoc::default(), None, None);
    assert_eq!(nothing.source, HurtboxSelection::Unauthored);
    assert!(nothing.volumes.is_empty());

    let authored_empty = resolve_hurtboxes(
        &HurtboxDoc {
            default: Some(HurtboxTimeline {
                keyframes: vec![HurtboxKeyframe {
                    at_s: 0.0,
                    volumes: vec![],
                }],
            }),
            poses: BTreeMap::new(),
            moves: BTreeMap::new(),
        },
        None,
        None,
    );
    assert_eq!(
        authored_empty.source,
        HurtboxSelection::Default,
        "an authored empty keyframe is a DECISION (invulnerable here), and must not \
         read as 'nobody authored anything'"
    );
    assert!(authored_empty.volumes.is_empty());
}

/// every documented pose must be REACHABLE, and every reachable pose
/// documented. The trap this pins is not a crash: a pose id that appears in
/// the vocabulary but that no simulation fact can produce lets content author a
/// profile for it, pass validation, and be silently ignored forever. Four ids
/// (`tumble`, `shield`, `ledge_hang`, `run`) sat in the module doc in exactly
/// that state, and `crouch` did too until it was given a fact.
///
/// The check is exhaustive over `body_pose`'s whole input space, so a new pose
/// name cannot land without a branch that produces it, and a deleted branch
/// cannot leave its name behind.
#[test]
fn the_pose_vocabulary_is_exactly_what_the_engine_can_write() {
    let mut reachable = std::collections::BTreeSet::new();
    for hitstun in [false, true] {
        for crouching in [false, true] {
            for airborne in [false, true] {
                reachable.insert(body_pose(hitstun, crouching, airborne));
            }
        }
    }
    let documented: std::collections::BTreeSet<&str> = BODY_POSES.iter().copied().collect();
    assert_eq!(
        reachable, documented,
        "⛔ a pose named in BODY_POSES that no fact produces is authored, valid, \
         and silently never selected"
    );
}

/// POISON: a body doing nothing must NOT read as crouching, or every idle silhouette in the game
/// changes.
#[test]
fn a_crouched_body_selects_its_crouch_profile() {
    assert_eq!(body_pose(false, true, false), POSE_CROUCH);
    assert_eq!(body_pose(false, false, false), POSE_IDLE);
    // Hitstun is a reaction the body did not choose; it outranks the stance.
    assert_eq!(body_pose(true, true, false), POSE_HITSTUN);
    // A stance change is what moved the silhouette, so it outranks mere altitude.
    assert_eq!(body_pose(false, true, true), POSE_CROUCH);
}

/// Rig packet 3's precedence: an authored MOVE override outranks the rig, and
/// the rig outranks the authored pose profiles and default. One authority per
/// tick; nothing reconciles two defaults.
#[test]
fn a_rig_outranks_authored_defaults_and_yields_to_a_move_override() {
    let doc = full_doc();
    let rig = || Some(boxes(6.0, 70.0));

    let during_move =
        resolve_hurtboxes_with_rig(Some(&doc), rig, Some(("swat", 0.05)), Some((POSE_HITSTUN, 0.5)));
    assert_eq!(during_move.source, HurtboxSelection::MoveOverride);
    assert_eq!(half_height(&during_move), 40.0);

    let in_hitstun = resolve_hurtboxes_with_rig(Some(&doc), rig, None, Some((POSE_HITSTUN, 0.5)));
    assert_eq!(in_hitstun.source, HurtboxSelection::RigDefault);
    assert_eq!(half_height(&in_hitstun), 70.0);

    // A move with no override is not a reason to leave the rig.
    let other_move =
        resolve_hurtboxes_with_rig(Some(&doc), rig, Some(("jab", 0.05)), Some((POSE_IDLE, 0.0)));
    assert_eq!(other_move.source, HurtboxSelection::RigDefault);

    // A rig with no hurt parts changes nothing.
    let no_parts = resolve_hurtboxes_with_rig(Some(&doc), || None, None, Some((POSE_HITSTUN, 0.5)));
    assert_eq!(no_parts, resolve_hurtboxes(&doc, None, Some((POSE_HITSTUN, 0.5))));

    // A rig alone is a complete source.
    let rig_only = resolve_hurtboxes_with_rig(None, rig, None, None);
    assert_eq!(rig_only.source, HurtboxSelection::RigDefault);
    assert_eq!(resolve_hurtboxes_with_rig(None, || None, None, None).source, HurtboxSelection::Unauthored);
}
