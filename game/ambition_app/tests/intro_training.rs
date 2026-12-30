//! The optional lesson uses the shared movement and hit paths.

#![cfg(feature = "rl_sim")]

use crate::common::{base, fixed_60hz_room_options};
use ambition_app::{AgentAction, AmbitionSim, Platformer2dSimHarness};
use ambition_platformer2d::{
    characters::actor::{BodyCombat, BodyHealth, CharacterForm},
    cutscene::ActiveCutscene,
    engine_core as ae,
    persistence::save::AmbitionGameSave,
    platformer::sim_id::SimId,
};

#[test]
fn the_first_view_on_the_cart_faces_the_speakers_toward_each_other() {
    let mut sim = crate::common::fixed_60hz_room_sim("intro_wake_room");
    for _ in 0..100 {
        sim.step(base());
    }
    assert_eq!(scene(&sim), Some("intro_wake"));
    let scout = body(&mut sim, "player_robot_v3").0;
    let host = body(&mut sim, "npc_creator").0;
    assert!(scout.facing * (host.pos.x - scout.pos.x) > 0.0 && host.facing * (scout.pos.x - host.pos.x) > 0.0,
        "Scout {:?} {} Garrett {:?} {}", scout.pos, scout.facing, host.pos, host.facing);
}

fn workshop(training: bool, rewind: usize) -> Platformer2dSimHarness {
    let mut save = ambition_platformer2d::session::AmbitionGameSaveData::default();
    save.set_flag("intro_wake_seen", true);
    save.set_flag("intro_training_active", training);
    let options = fixed_60hz_room_options("intro_wake_room").with_save(save);
    let mut sim = Platformer2dSimHarness::new_with_options(
        options.with_sync_test_rollback_settings(rewind, 12),
    )
    .expect("the workshop builds");
    for _ in 0..30 {
        sim.step(base());
    }
    sim
}

fn scene(sim: &Platformer2dSimHarness) -> Option<&str> {
    sim.world().resource::<ActiveCutscene>().iter().next().map(|playing| playing.script_id())
}

fn body(sim: &mut Platformer2dSimHarness, form: &str) -> (ae::BodyKinematics, BodyHealth) {
    let world = sim.world_mut();
    world
        .query::<(&SimId, &CharacterForm, &ae::BodyKinematics, &BodyHealth)>()
        .iter(world)
        .filter(|(_, worn, ..)| worn.id() == form)
        .min_by(|(left, ..), (right, ..)| left.cmp(right))
        .map(|(_, _, kin, health)| (*kin, *health))
        .expect("the body is present")
}

fn finish_scene(sim: &mut Platformer2dSimHarness) {
    for tick in 0..240 {
        if scene(sim).is_none() {
            return;
        }
        sim.step(AgentAction {
            confirm: tick % 10 == 0,
            ..base()
        });
    }
    panic!("the scene did not finish: {:?}", scene(sim));
}

#[test]
fn the_lesson_waits_for_a_landing_and_a_real_hit_under_rewinds() {
    // Rewinding four frames replays every step the lesson takes; a pass at
    // zero ran the same lesson without the comparison.
    for rewind in [4] {
        let mut sim = workshop(true, rewind);
        for attempt in 0..2 {
            sim.world_mut()
                .resource_mut::<AmbitionGameSave>()
                .data_mut()
                .set_flag("intro_training_active", true);
            sim.teleport_player((500.0, 1096.0));
            sim.rebase_rollback_history().unwrap();
            for _ in 0..90 {
                sim.step(base());
            }
            assert!(
                scene(&sim).is_none(),
                "attempt {attempt}: waiting does not complete the exercise"
            );
            for tick in 0..150 {
                sim.step(AgentAction {
                    move_x: if tick < 21 { -1.0 } else { 0.0 },
                    jump: tick == 0,
                    jump_held: tick < 25,
                    jump_released: tick == 25,
                    ..base()
                });
                if scene(&sim) == Some("intro_training_combat") {
                    break;
                }
            }
            let teacher = body(&mut sim, "npc_creator").0;
            let world = sim.world_mut();
            let learner = *world.query_filtered::<&ae::BodyKinematics, ambition_platformer2d::platformer::markers::PrimaryPlayerOnly>()
                .single(world).unwrap();
            assert_eq!(
                scene(&sim),
                Some("intro_training_combat"),
                "a real jump lands on the block, Scout at {:?}, Garrett at {:?}", learner.pos, teacher.pos
            );
            if attempt == 0 {
                finish_scene(&mut sim);
            }
            // A swing out of reach does not pass the combat exercise.
            for tick in 0..60 {
                sim.step(AgentAction {
                    attack: tick == 0,
                    ..base()
                });
            }
            assert_ne!(scene(&sim), Some("intro_training_finished"), "a missed swing does not pass combat");
            let mut hit_landed = false;
            for tick in 0..180 {
                sim.step(AgentAction {
                    move_x: if tick < 25 { 1.0 } else { 0.0 },
                    attack: tick >= 25 && tick % 20 == 0,
                    ..base()
                });
                let world = sim.world_mut();
                hit_landed |= world
                    .query::<(&CharacterForm, &BodyCombat)>()
                    .iter(world)
                    .any(|(form, combat)| {
                        form.id() == "practice_sandbag" && combat.recently_struck()
                    });
                if scene(&sim) == Some("intro_training_finished") {
                    break;
                }
            }
            let bag = body(&mut sim, "practice_sandbag");
            let world = sim.world_mut();
            let learner = *world.query_filtered::<&ae::BodyKinematics, ambition_platformer2d::platformer::markers::PrimaryPlayerOnly>()
            .single(world).unwrap();
            assert!(hit_landed, "rewind {rewind}: the shared hit path hits the bag; bag {bag:?}, learner {learner:?}");
            assert_eq!(scene(&sim), Some("intro_training_finished"));
            finish_scene(&mut sim);
            for _ in 0..15 {
                sim.step(base());
            }
            let save = sim.world().resource::<AmbitionGameSave>();
            assert!(save.data().flag("intro_training_complete"));
            assert!(
                !save.data().flag("intro_raiders_coming"),
                "practice does not call the raid"
            );
            sim.rollback_health().unwrap();
            assert_eq!(
                sim.world()
                    .resource::<ambition_platformer2d::extension::ExtensionFaults>()
                    .total,
                0
            );
        }
    }
}

#[test]
fn the_raiders_wait_in_view_until_the_last_line_is_dismissed() {
    let mut sim = workshop(false, 0);
    sim.teleport_player((1080.0, 1096.0));
    // Scout rests; the night falls and Garrett bars the door before the raid.
    crate::common::walk::rest_for_the_night(&mut sim);
    let mut saw_raider = false;
    let mut charge_released = false;
    let mut saw_bar = false;
    let mut saw_breach = false;
    // No charge lies on the workshop floor: the raiders carry theirs.
    {
        let world = sim.world_mut();
        let floor_bombs = world.query::<&ambition_platformer2d::held_items::GroundItem>()
            .iter(world).filter(|item| item.spec.id == "bomb").count();
        assert_eq!(floor_bombs, 0, "no bomb lies on the workshop floor before the raid");
    }
    for tick in 0..1500 {
        let world = sim.world_mut();
        // The charge the raid scene bound (`breach_bomb`, drawn from the
        // breaching raider's pouch) is released: thrown.
        let bound: Vec<SimId> = world.resource::<ActiveCutscene>().iter()
            .filter_map(|scene| scene.role("breach_bomb"))
            .map(|id| SimId::from_snapshot(id.to_owned()))
            .collect();
        charge_released |= world.query::<(&SimId, &ambition_platformer2d::held_items::ReleasedAs)>()
            .iter(world).any(|(id, _)| bound.contains(id));
        for (id, door) in world.query::<(&SimId, &ambition_platformer2d::breakables::BreakableFeature)>().iter(world) {
            if *id == SimId::placement("intro_barn_door") {
                if door.broken() {
                    assert!(saw_bar && charge_released, "the blast must follow the throw");
                    saw_breach = true;
                } else {
                    assert!(door.blast_only());
                    saw_bar = true;
                }
            }
        }
        let active = sim.world().resource::<ActiveCutscene>();
        let raider_speaks = active.iter().any(|playing| playing.presentation.speaker_character_id == "npc_lab_raider");
        if raider_speaks {
            let (creator, creator_health) = body(&mut sim, "npc_creator");
            assert!(
                (creator.pos.x - 1060.0).abs() < 24.0,
                "the Creator reaches the bench: {creator:?}"
            );
            assert!(saw_breach && !sim.world().resource::<AmbitionGameSave>().data().flag("intro_door_barred"),
                "the charge broke the bar on the barn door");
            let world = sim.world_mut();
            let raiders: Vec<_> = world.query::<(&CharacterForm, &ae::BodyKinematics)>()
                .iter(world)
                .filter(|(form, _)| form.id() == "npc_lab_raider")
                .map(|(_, body)| body.pos.x)
                .collect();
            assert_eq!(raiders.len(), 3);
            assert!(raiders.iter().all(|x| *x < 1320.0), "the three raiders entered: {raiders:?}");
            for _ in 0..180 {
                sim.step(base());
            }
            assert_eq!(
                body(&mut sim, "npc_creator").1,
                creator_health,
                "reading does not expose the Creator to attacks"
            );
            assert!(
                sim.world()
                    .resource::<ActiveCutscene>()
                    .iter()
                    .any(|playing| playing.presentation.speaker_character_id == "npc_lab_raider"),
                "the raider stopped speaking"
            );
            saw_raider = true;
            break;
        }
        sim.step(AgentAction {
            confirm: tick % 20 == 0,
            ..base()
        });
    }
    assert!(saw_raider, "the arrival scene reaches its staged raider");
    finish_scene(&mut sim);
    let before = body(&mut sim, "player_robot_v3").1.current();
    // Attribute accepted health damage, not just a victim's flash. The
    // player never attacks here; Garrett should contribute a raider's worth
    // of damage, rather than merely registering one civilian swipe.
    use ambition_platformer2d::damage::BodyHitResolved;
    use bevy::prelude::{Entity, Messages};
    let (dennis, raiders) = {
        let world = sim.world_mut();
        let mut query = world.query::<(Entity, &CharacterForm)>();
        let dennis = query.iter(world)
            .find(|(_, form)| form.id() == "npc_creator").unwrap().0;
        let raiders: Vec<_> = query.iter(world)
            .filter(|(_, form)| form.id() == "npc_lab_raider")
            .map(|(entity, _)| entity).collect();
        assert_eq!(raiders.len(), 3);
        (dennis, raiders)
    };
    let mut receipts = sim.world().resource::<Messages<BodyHitResolved>>().get_cursor_current();
    let mut dennis_damage = 0;
    let mut raider_struck = false;
    for _ in 0..480 {
        sim.step(base());
        for hit in receipts.read(sim.world().resource::<Messages<BodyHitResolved>>()) {
            if hit.attacker == Some(dennis) && raiders.contains(&hit.body) {
                dennis_damage += hit.resolution.damage_applied();
            }
        }
        let world = sim.world_mut();
        for (form, combat) in world.query::<(&CharacterForm, &BodyCombat)>().iter(world) {
            if form.id() == "player_robot_v3" && combat.recently_struck() {
                raider_struck = true;
            }
        }
        if dennis_damage >= 5 && raider_struck { break; }
    }
    assert!(raider_struck && body(&mut sim, "player_robot_v3").1.current() < before,
        "the raiders strike Scout while Scout remains idle");
    assert!(dennis_damage >= 5,
        "Garrett contributes at least one raider's health in eight seconds: {dennis_damage}");
    assert!(body(&mut sim, "npc_creator").1.current() > 0,
        "Garrett lives until the scripted bomb injury");
}

/// The practice bag takes a jab and dies to a smash, and the smash plays one
/// of its two brutality deaths: its `mortality` and `death` trees, read from
/// the hit's verb family, under rewinds.
#[test]
fn the_practice_bag_dies_to_a_smash_and_plays_a_brutality_death() {
    use ambition_platformer2d::combat::{components::DeathBeat, CombatCapabilities};
    use ambition_platformer2d::sim::AttackStrengthHint;

    let mut sim = workshop(false, 4);
    let bag = body(&mut sim, "practice_sandbag").0;
    sim.teleport_player((bag.pos.x + 110.0, bag.pos.y - 24.0));
    sim.rebase_rollback_history().unwrap();
    for tick in 0..40 {
        sim.step(AgentAction { move_x: if tick >= 26 { -1.0 } else { 0.0 }, ..base() });
    }
    let mut struck = false;
    for tick in 0..60 {
        sim.step(AgentAction {
            move_x: if tick == 0 { -1.0 } else { 0.0 },
            attack: tick == 0,
            attack_strength: AttackStrengthHint::Tilt,
            ..base()
        });
        let world = sim.world_mut();
        struck |= world
            .query::<(&CharacterForm, &BodyCombat)>()
            .iter(world)
            .any(|(form, combat)| form.id() == "practice_sandbag" && combat.recently_struck());
    }
    let after_jab = body(&mut sim, "practice_sandbag").1;
    assert!(struck, "the jab lands on the bag");
    assert!(after_jab.alive(), "the bag survives a jab: {after_jab:?}");

    // The player's moves, for the failure message: a smash that missed and a
    // smash that landed untagged read differently.
    let mut smashed = Vec::new();
    for tick in 0..90 {
        {
            use ambition_platformer2d::combat::moveset::MovePlayback;
            let world = sim.world_mut();
            if let Some(pb) = world.query_filtered::<&MovePlayback, ambition_platformer2d::platformer::markers::PrimaryPlayerOnly>().iter(world).next() {
                smashed.push(pb.spec.id.to_string());
            }
        }
        sim.step(match tick {
            0 => AgentAction {
                move_x: -1.0,
                attack: true,
                attack_held: true,
                attack_strength: AttackStrengthHint::Smash,
                ..base()
            },
            _ => base(),
        });
    }
    let world = sim.world_mut();
    let (health, beat, caps) = world
        .query::<(&CharacterForm, &BodyHealth, &DeathBeat, &CombatCapabilities)>()
        .iter(world)
        .find(|(form, ..)| form.id() == "practice_sandbag")
        .map(|(_, health, beat, caps)| (*health, *beat, caps.clone()))
        .expect("the bag is present");
    smashed.dedup();
    assert!(!health.alive(), "a smash kills the bag: {health:?}, moves {smashed:?}");
    let row = caps
        .death_style(beat.style)
        .and_then(|style| style.row.as_ref())
        .map(|row| row.0.clone());
    assert!(
        matches!(row.as_deref(), Some("death_brutality" | "death_brutality_shred")),
        "the smash plays a brutality row, not the plain death: {row:?} ({beat:?})"
    );
    for _ in 0..140 {
        sim.step(base());
    }
    let (returned, health) = body(&mut sim, "practice_sandbag");
    assert!(health.alive(), "the bag returns without a room change");
    assert!((returned.pos.x - bag.pos.x).abs() < 1.0);
    sim.rollback_health().unwrap();
}
