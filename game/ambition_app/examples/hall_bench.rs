//! The production ROLLBACK host, headless, in one room, for N ticks: wall time
//! per tick, from the clock, with no Tracy layer in the process.
//!
//! Why this exists next to `--headless -- --start-room X`: that flag selects
//! the direct sandbox host, which installs no rollback session, so its
//! per-tick numbers are not the shipped simulation's. This drives the same
//! `Platformer2dSimHarness` the integration tests use, with the shipped local
//! session (a sync test at `check_distance: 0`), so `GgrsSchedule` is the
//! thing being timed.
//!
//! ```sh
//! AMBITION_ACTOR_POPULATION_CAP=64 cargo run --example hall_bench --profile profiling -- --ticks 3000
//! ```
//!
//! Set `AMBITION_PROFILE_CENSUS=1` for the `[census] sim_phases` rows on stderr.

use std::time::Instant;

use ambition_app::{
    AgentAction, AmbitionSim, Platformer2dSimHarness, Platformer2dSimHarnessOptions,
    TimestepMode,
};
use ambition_platformer2d::actors::body::navigation::RoomNavigation;
use ambition_platformer2d::actors::body::perception::PerceptionPeers;
use ambition_platformer2d::characters::brain::{Brain, StateMachineCfg};
use ambition_platformer2d::engine_core::navigation::NavigationMethod;
use ambition_platformer2d::engine_core::movement::SettledMotion;

fn main() {
    let mut room = "hall_of_characters".to_string();
    let mut ticks: usize = 3000;
    let mut warmup: usize = 300;
    let mut navigation = None;
    let mut full_steps = false;
    let mut route_maps = false;
    let mut at_x: Option<f32> = None;
    let mut cross = 0.0;
    let mut cross_from = None;
    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--room" => room = it.next().expect("--room ID"),
            "--ticks" => ticks = it.next().expect("--ticks N").parse().expect("--ticks N"),
            "--warmup" => warmup = it.next().expect("--warmup N").parse().expect("--warmup N"),
            "--full-steps" => full_steps = true,
            "--route-maps" => route_maps = true,
            // Where along the room the player stands (px).
            "--at" => at_x = Some(it.next().expect("--at X").parse().expect("--at X")),
            "--navigation" => navigation = Some(match it.next().as_deref() {
                Some("local") => NavigationMethod::LocalGround,
                Some("ground") => NavigationMethod::ConnectedGround,
                Some("approximate") => NavigationMethod::Approximate,
                Some("hybrid") => NavigationMethod::Hybrid,
                Some("native") => NavigationMethod::SimulationBacked,
                _ => panic!("--navigation needs local, ground, approximate, hybrid, or native"),
            }),
            // Carry the player along the room at this speed (px/s), at one height.
            "--cross" => cross = it.next().expect("--cross SPEED").parse::<f32>().expect("--cross SPEED"),
            other => {
                eprintln!("hall_bench: unknown argument {other}");
                std::process::exit(2);
            }
        }
    }

    let options = Platformer2dSimHarnessOptions::default()
        .with_timestep(TimestepMode::fixed_60hz())
        .with_required_start_room(room.clone())
        // The shipped local session: a sync test that never re-simulates.
        .with_sync_test_rollback_settings(0, 12);
    let entered_at = Instant::now();
    let mut sim = Platformer2dSimHarness::new_with_options(options).expect("harness");

    let idle = AgentAction::default();
    if let Some(method) = navigation {
        sim.step(idle);
        let world = sim.world_mut();
        let mut changed = 0;
        for mut brain in world.query::<&mut Brain>().iter_mut(world) {
            if let Brain::StateMachine(StateMachineCfg::Roam { cfg, .. }) = &mut *brain {
                cfg.navigation = method;
                changed += 1;
            }
        }
        assert!(changed > 0, "the benchmark needs at least one Roam brain");
        println!("[hall_bench] navigation_method={method:?} roaming_bodies={changed}");
    }
    if let Some(x) = at_x {
        sim.step(idle);
        let world = sim.world_mut();
        for mut body in world.query_filtered::<&mut ambition_platformer2d::engine_core::BodyKinematics,
            bevy::prelude::With<ambition_platformer2d::platformer::markers::PlayerEntity>>().iter_mut(world) {
            body.pos.x = x;
        }
    }
    for _ in 0..warmup {
        sim.step(idle);
    }
    // LOUD if the room is not the one asked for: a benchmark of the wrong room
    // reports a number for the right one.
    let active = sim.observation().active_room;
    assert_eq!(active, room, "after {warmup} ticks the active room is {active:?}, not {room:?}");
    println!("[hall_bench] warmup={warmup} through_warmup_ms={:.1}", entered_at.elapsed().as_secs_f64() * 1000.0);
    report_navigation("after_warmup", sim.world().resource::<RoomNavigation>());
    if route_maps {
        use bevy::ecs::system::RunSystemOnce as _;
        sim.world_mut().run_system_once(time_route_maps).expect("the route maps are timed");
        return;
    }
    if full_steps {
        let world = sim.world_mut();
        let entities: Vec<_> = world
            .query_filtered::<bevy::prelude::Entity, bevy::prelude::With<SettledMotion>>()
            .iter(world).collect();
        for entity in entities {
            world.entity_mut(entity).remove::<SettledMotion>();
        }
    }

    // One-second windows of wall time per tick, so the printed number is a
    // median over windows rather than a mean a single hitch can own.
    let mut windows: Vec<f64> = Vec::new();
    let mut window_start = Instant::now();
    let mut window_ticks = 0usize;
    let run_start = Instant::now();
    let mut rollouts = sim.world().resource::<RoomNavigation>().preparation_work().rollouts;
    for tick in 0..ticks {
        if cross != 0.0 {
            let world = sim.world_mut();
            for mut body in world.query_filtered::<&mut ambition_platformer2d::engine_core::BodyKinematics,
                bevy::prelude::With<ambition_platformer2d::platformer::markers::PlayerEntity>>().iter_mut(world) {
                let next = cross_from.get_or_insert(body.pos);
                next.x += cross / 60.0;
                body.pos = *next;
                body.vel = Default::default();
            }
        }
        let step = Instant::now();
        sim.step(idle);
        let took = step.elapsed().as_secs_f64() * 1000.0;
        if took > 100.0 {
            println!("[hall_bench] tick={tick} long_tick_ms={took:.0} room={}", sim.observation().active_room);
        }
        // A map made with the movement kernel is the long stop of a tick: say
        // who was on the way somewhere when it was made.
        let now = sim.world().resource::<RoomNavigation>().preparation_work().rollouts;
        if now != rollouts {
            println!("[hall_bench] tick={tick} route_map rollouts={} ms={:.0}", now - rollouts, step.elapsed().as_secs_f64() * 1000.0);
            rollouts = now;
            report_travelers(sim.world_mut());
        }
        window_ticks += 1;
        let elapsed = window_start.elapsed();
        if elapsed.as_secs_f64() >= 1.0 {
            windows.push(elapsed.as_secs_f64() * 1000.0 / window_ticks as f64);
            window_start = Instant::now();
            window_ticks = 0;
        }
    }
    let total_ms = run_start.elapsed().as_secs_f64() * 1000.0;
    windows.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let median = windows.get(windows.len() / 2).copied().unwrap_or(total_ms / ticks as f64);
    let cap = std::env::var("AMBITION_ACTOR_POPULATION_CAP").unwrap_or_default();
    println!(
        "[hall_bench] room={room} cap={cap:?} ticks={ticks} windows={} ms_per_tick median={median:.3} mean={:.3} min={:.3} max={:.3}",
        windows.len(),
        total_ms / ticks as f64,
        windows.first().copied().unwrap_or(f64::NAN),
        windows.last().copied().unwrap_or(f64::NAN),
    );
    report_navigation("after_run", sim.world().resource::<RoomNavigation>());
    println!("[hall_bench] peer_rows={}", sim.world().resource::<PerceptionPeers>().row_count());
    let world = sim.world_mut();
    let players: Vec<_> = world.query_filtered::<&ambition_platformer2d::engine_core::BodyKinematics,
        bevy::prelude::With<ambition_platformer2d::platformer::markers::PlayerEntity>>().iter(world).map(|body| body.pos).collect();
    let asleep: Vec<_> = world.query_filtered::<(&ambition_platformer2d::engine_core::BodyKinematics, &Brain),
        bevy::prelude::With<ambition_platformer2d::actors::body::dormancy::Dormant>>().iter(world)
        .map(|(body, brain)| (body.pos.x.round(), brain.navigation_request(1.0 / 60.0, true).is_some())).collect();
    println!("[hall_bench] players={players:?} asleep(x, navigates)={asleep:?}");
    let mut settled = world.query::<&SettledMotion>();
    let total = settled.iter(world).count();
    let reused = settled.iter(world).filter(|motion| motion.reused()).count();
    println!("[hall_bench] reused_last_tick={reused} cached_bodies={total}");
    let mut statuses = std::collections::BTreeMap::new();
    for motion in settled.iter(world) {
        *statuses.entry(motion.status()).or_insert(0usize) += 1;
    }
    println!("[hall_bench] motion={statuses:?}");
    // Who still pays for a whole step, and why.
    let mut stepped: Vec<_> = world
        .query::<(&SettledMotion, &ambition_platformer2d::engine_core::BodyKinematics, Option<&bevy::prelude::Name>)>()
        .iter(world)
        .filter(|(motion, ..)| !motion.reused())
        .map(|(motion, body, name)| format!("{:?} x={:.0} v=({:.0},{:.0}) {}", motion.status(), body.pos.x, body.vel.x, body.vel.y,
            name.map_or("?", |name| name.as_str())))
        .collect();
    stepped.sort();
    println!("[hall_bench] stepped:\n  {}", stepped.join("\n  "));
}

/// Build the route map of each kind of body in the room: of the whole room, and
/// of the band the body is in.
fn time_route_maps(
    geometry: bevy::prelude::Query<&ambition_platformer2d::engine_core::RoomGeometry>,
    bodies: bevy::prelude::Query<(
        &ambition_platformer2d::characters::actor::CharacterForm,
        &ambition_platformer2d::engine_core::movement::MotionModel,
        &ambition_platformer2d::engine_core::BodyAbilities,
        &ambition_platformer2d::engine_core::BodyKinematics,
        &ambition_platformer2d::engine_core::BodyBaseSize,
        &ambition_platformer2d::platformer::frame_env::ResolvedMotionFrame,
    )>,
) {
    use ambition_platformer2d::world::navigation::{geometry_stamp, NavBand, NavGraphCache, NavGraphKey};
    let world = &geometry.single().expect("one live room").0;
    let stamp = geometry_stamp(world, &[]);
    let mut seen: Vec<NavGraphKey> = Vec::new();
    for (form, model, abilities, kin, base, frame) in &bodies {
        let key = NavGraphKey::from_stamp(stamp, model.spec(), abilities.abilities, kin.canonical_size, kin.material, *base, frame.get());
        if seen.contains(&key) {
            continue;
        }
        seen.push(key);
        let band = NavBand::of(world.size, frame.get().side(), kin.pos, []);
        let time = |key: NavGraphKey| {
            let mut cache = NavGraphCache::with_capacity(1);
            cache.ground(&key, world);
            let start = Instant::now();
            let (surfaces, links) = cache.get_or_build_measured(key, world, &[], None)
                .map_or((0, 0), |graph| (graph.ground.surfaces.len(), graph.links.len()));
            (start.elapsed().as_secs_f64() * 1000.0, surfaces, links, cache.preparation_work().rollouts)
        };
        println!("[hall_bench] route_map {} fly={} whole={:.1?} band={:.1?} estimated={:.1?}", form.id(), abilities.abilities.fly,
            time(key), time(key.in_band(band)), time(key.estimated()));
    }
}

fn report_travelers(world: &mut bevy::prelude::World) {
    use ambition_platformer2d::actors::body::{errand::Errand, visit::Visit};
    let mut bodies = world.query::<(
        &ambition_platformer2d::platformer::sim_id::SimId,
        &ambition_platformer2d::engine_core::BodyKinematics,
        &Brain,
        Option<&Visit>,
        Option<&Errand>,
    )>();
    for (id, body, brain, visit, errand) in bodies.iter(world) {
        if let Some(request) = brain.navigation_request(1.0 / 60.0, true) {
            println!("[hall_bench]   {} at={:.0?} method={:?} leg={:?} visit={:.0?} errand={}", id.as_str(), body.pos,
                request.method, request.next_leg, visit.map(|visit| visit.place), errand.is_some());
        }
    }
}

fn report_navigation(boundary: &str, navigation: &RoomNavigation) {
    let preparation = navigation.preparation_work();
    let refinement = navigation.refinement_work();
    println!(
        "[hall_bench] nav={boundary} kept={} questions={} ground_maps={} motion_measures={} graphs={} candidates={} broad_queries={} sweeps={} rollouts={} slope_rollouts={} refined={} retained={} refinement_rollouts={}",
        navigation.len(), navigation.questions(), navigation.ground_preparations(), navigation.motion_measures(), navigation.builds(),
        preparation.candidate_pairs, preparation.clearance_queries, preparation.clearance_sweeps, preparation.rollouts, preparation.slope_rollouts,
        refinement.attempted, refinement.retained, refinement.kernel.rollouts,
    );
}
