use std::sync::{Arc, Mutex};

use ambition_platformer2d::characters::actor::character_catalog::CharacterCatalog;
use ambition_platformer2d::characters::brain::Brain;
use ambition_platformer2d::characters::move_damage::{move_timing_over, MoveTiming};
use ambition_platformer2d::combat::authored_coverage::authored_coverage_over;
use ambition_platformer2d::combat::authored_volumes::AuthoredAttackVolumeResolver;
use ambition_platformer2d::combat::moveset::{ActorMoveset, MovePlayback};
use ambition_platformer2d::combat::rules::CombatTuningOf;
use ambition_platformer2d::combat::strike::Hitbox;
use ambition_platformer2d::engine_core as ae;
use ambition_platformer2d::entity_catalog::{ClipPhase, WindowTag};
use bevy::ecs::system::RunSystemOnce;
use bevy::prelude::{Entity, In};

const ALICE: &str = "npc_alice";
const MOVE: &str = "hash_collision";

#[derive(Clone)]
struct Sample {
    phase: ClipPhase,
    volume: Option<ae::CombatVolume>,
}

#[test]
#[ignore = "requires the published Alice hit track and a live Smash round"]
fn hash_forecast_and_live_strikes_use_the_same_source_samples() {
    for retimed in [false, true] {
        let pack = ambition_demo_smash::smash_pack::PACK.prepared();
        let roster = ambition_demo_smash::smash_roster(&pack, [ALICE, ALICE]);
        let mut app = crate::common::smash::live_round(roster);
        let human = crate::common::smash::seat(&mut app, 0);
        let cpu = crate::common::smash::seat(&mut app, 1);
        let brain = app.world().get::<Brain>(cpu).expect("seat one has a fighter brain").clone();
        crate::common::smash::stand_down_rivals(&mut app, 0);
        for _ in 0..90 {
            let settled = [human, cpu].into_iter().all(|seat| {
                app.world().get::<ae::BodyGroundState>(seat).is_some_and(|ground| ground.on_ground)
            });
            if settled {
                break;
            }
            app.update();
        }
        for seat in [human, cpu] {
            assert!(app.world().get::<ae::BodyGroundState>(seat).unwrap().on_ground);
        }

        if retimed {
            let timings = [(
                MOVE.to_owned(),
                MoveTiming {
                    hit_s: 0.08,
                    last_s: 0.27,
                    total_s: 0.90,
                    landing_lag_s: None,
                    swing: None,
                },
            )]
            .into();
            for seat in [human, cpu] {
                let mut moveset = app.world_mut().get_mut::<ActorMoveset>(seat).unwrap();
                moveset.0 = move_timing_over(&timings, moveset.0.clone()).expect("Hash has active windows");
            }
        }
        let spec = app.world().get::<ActorMoveset>(human).unwrap().0.moves.iter()
            .find(|spec| spec.id == MOVE).expect("Alice has Hash Collision").clone();
        let active: Vec<_> = spec.windows.iter().enumerate()
            .filter(|(_, window)| window.tag == WindowTag::Active).collect();
        assert_eq!(active.len(), 3);
        let size = app.world().get::<ae::BodyKinematics>(human).unwrap().canonical_size;
        let art_floor = app.world_mut().run_system_once_with(
            |In(seat): In<Entity>, tuning: CombatTuningOf| {
                tuning.of(seat).map_or(0.0, |rules| rules.art_hit_area_min)
            },
            human,
        ).unwrap();

        let reads = Arc::new(Mutex::new(Vec::<Sample>::new()));
        let native = app.world().resource::<AuthoredAttackVolumeResolver>().clone();
        let recorded = reads.clone();
        let resolver = native.clone();
        app.world_mut().insert_resource(AuthoredAttackVolumeResolver::from_closure(
            move |catalog, character, clip, size, quad, phase| {
                let volume = resolver.resolve(catalog, character, clip, size, quad, phase);
                if character == Some(ALICE) && clip == MOVE {
                    recorded.lock().unwrap().push(Sample {
                        phase: phase.expect("move samples have a source phase"),
                        volume: volume.clone(),
                    });
                }
                volume
            },
        ));

        app.world_mut().entity_mut(cpu).insert(brain);
        for _ in 0..30 {
            app.update();
            assert!(app.world().get::<MovePlayback>(cpu).is_none_or(|playback| playback.spec.id != MOVE));
            if reads.lock().unwrap().len() >= active.len() {
                break;
            }
        }
        // The CPU has yet to start Hash. These reads came from the forecast.
        let forecast = std::mem::take(&mut *reads.lock().unwrap());
        assert!(forecast.len() >= active.len(), "the CPU never forecast Hash");
        let forecast = &forecast[..active.len()];
        let expected: Vec<_> = active.iter().zip(forecast).enumerate().map(|(i, ((index, w), sample))| {
            let phase = spec.clip_phase_at(w.start_s);
            assert_eq!(sample.phase, phase, "forecast window {i}");
            assert_eq!(sample.volume.is_some(), i == 2, "the published track has a hull only at the launcher");
            authored_coverage_over(&spec, &|_, sampled| {
                assert_eq!(sampled, phase);
                sample.volume.as_ref().map(|volume| {
                    if art_floor > 0.0 {
                        volume.at_least(ae::Vec2::splat(art_floor * size.y))
                    } else {
                        volume.clone()
                    }
                })
            }, |candidate| candidate == *index).unwrap()
        }).collect();

        let catalog = app.world().resource::<CharacterCatalog>();
        let jab = |phase| native.resolve(catalog, Some(ALICE), "jab", size, None, Some(ClipPhase::new(phase)));
        let coarse = jab(0.0).expect("Alice's jab publishes a coarse hull");
        assert_eq!(jab(1.0), Some(coarse), "a coarse row is independent of the sample phase");
        let launcher_start = active[2].1.start_s;
        let launcher_at = |phase| native.resolve(catalog, Some(ALICE), MOVE, size, None, Some(ClipPhase::new(phase)));
        assert!(launcher_at(launcher_start).is_none(), "move seconds miss the published launcher cell");
        if retimed {
            assert!(launcher_at(launcher_start / spec.duration_s).is_none(),
                "the selected clock must miss the published launcher cell");
        }

        crate::common::smash::stand_down_rivals(&mut app, 0);
        let mut strikes = Vec::new();
        for tick in 0..75 {
            ambition_platformer2d::sim::drive_control_frame(app.world_mut(), ae::ControlFrame {
                axis_y: if tick == 0 { 1.0 } else { 0.0 },
                special_pressed: tick == 0,
                special_held: tick == 0,
                ..Default::default()
            });
            app.update();
            let world = app.world_mut();
            let kin = *world.get::<ae::BodyKinematics>(human).unwrap();
            let mut query = world.query::<(Entity, &Hitbox)>();
            for (entity, hitbox) in query.iter(world).filter(|(_, hitbox)| hitbox.owner == human) {
                if strikes.iter().any(|(seen, _, _, _)| *seen == entity) {
                    continue;
                }
                let volume = hitbox.world_volume(Some(&kin)).unwrap();
                let is_hull = matches!(volume, ae::CombatVolume::Convex { .. });
                let bounds = volume.bounds();
                let (lower_x, upper_x) = if hitbox.facing < 0.0 {
                    (kin.pos.x - bounds.max.x, kin.pos.x - bounds.min.x)
                } else {
                    (bounds.min.x - kin.pos.x, bounds.max.x - kin.pos.x)
                };
                let extent = (lower_x, bounds.min.y - kin.pos.y, upper_x, bounds.max.y - kin.pos.y);
                strikes.push((entity, hitbox.damage, is_hull, extent));
            }
            if strikes.len() >= active.len() {
                break;
            }
        }

        let live = reads.lock().unwrap();
        assert_eq!(live.len(), active.len(), "each active window samples once");
        assert_eq!(strikes.len(), active.len(), "a down-special press opens three strikes");
        for (i, ((actual_read, predicted_read), (_, damage, hull, actual))) in
            live.iter().zip(forecast).zip(strikes).enumerate()
        {
            assert_eq!(actual_read.phase, predicted_read.phase, "live window {i}");
            assert_eq!(actual_read.volume, predicted_read.volume, "body-local sample for window {i}");
            assert_eq!(damage, if i == 2 { 10 } else { 2 });
            assert_eq!(hull, i == 2);
            let wanted = &expected[i];
            for (actual, expected) in [
                (actual.0, wanted.min.0), (actual.1, wanted.min.1),
                (actual.2, wanted.max.0), (actual.3, wanted.max.1),
            ] {
                assert!((actual - expected).abs() < 0.01, "retimed={retimed} window={i}: {actual} vs {expected}");
            }
            println!("retimed={retimed} window={i} selected={:.4} phase={:?} hull={hull} bounds={actual:?}",
                active[i].1.start_s, actual_read.phase);
        }
    }
}
