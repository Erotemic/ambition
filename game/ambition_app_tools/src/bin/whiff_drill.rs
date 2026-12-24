//! A scripted whiffer against a CPU: does the CPU punish a predictable miss?
//!
//! Seat 0 is driven through ordinary control frames (the same presses
//! `moveset_render` makes): it stands its ground, faces the CPU, and throws
//! one verb on a fixed cadence. Seat 1 is a CPU fighter at the asked rung. It
//! decides where to stand; nothing in the brain knows this is a drill.
//!
//! Each swing is classed by what the engine resolved:
//!
//! * `hit`      the swing connected (the CPU stood in it);
//! * `stuffed`  the whiffer took damage before its active window ended;
//! * `punished` the swing missed and the whiffer took damage during its own
//!   recovery (from the end of the active window to the end of the move,
//!   plus a short grace for a hit already in flight);
//! * `missed`   the swing missed and nothing answered it.
//!
//! The question it answers is the tactical-intent experiment's fixture A
//! (`docs/planning/engine/fighter-brain.md#tactical-intent-experiment-deferred-not-active-brain-work`): with the window
//! there (`scripts/measure/smash_punish_windows.py`), does the CPU take it?
//!
//! ```bash
//! cargo run -p ambition_app_tools --features game --bin whiff_drill -- \
//!     --whiffer pugnacious_polygon --verb smash_forward --cpu pointed_polygon --level 9 --seconds 60
//! ```
#[allow(dead_code)]
#[path = "../probe_stage.rs"]
mod probe_stage;

use ambition_platformer2d::game_shell::{ShellCommand, ShellRouteId};
use ambition_sim_harness::move_exercise;
use bevy::prelude::*;
use clap::Parser;

/// Ticks past the end of the whiffer's move in which a landing hit still
/// counts as the punish: a strike already in flight.
const PUNISH_GRACE_TICKS: u32 = 4;

#[derive(Parser)]
#[command(name = "whiff_drill", about = "A scripted whiffer against a CPU fighter")]
struct Args {
    /// The fighter that throws the verb on a cadence (seat 0, scripted).
    #[arg(long)]
    whiffer: String,
    /// The repertoire verb it throws (see `move_exercise::VERBS`).
    #[arg(long)]
    verb: String,
    /// The CPU fighter under test (seat 1).
    #[arg(long)]
    cpu: String,
    /// The CPU's ladder rung.
    #[arg(long, default_value_t = 9)]
    level: u8,
    /// Seconds of drill after the match goes live.
    #[arg(long, default_value_t = 60.0)]
    seconds: f32,
    /// Ticks between the end of one swing and the next press.
    #[arg(long, default_value_t = 40)]
    rest_ticks: u32,
    /// Wait for the CPU within this center gap before each press.
    #[arg(long)]
    press_gap: Option<f32>,
    /// Start the whiffer at this damage percent.
    #[arg(long, default_value_t = 0, value_parser = clap::value_parser!(i32).range(0..))]
    whiffer_damage: i32,
    /// Run the CPU with the tactical intent on (every rung of the shipped
    /// ladder, `tactics: true`): the experiment's arm against the baseline.
    #[arg(long)]
    tactics: bool,
    /// Hit practice in place of the CPU: seat 1 stands still, and before each
    /// press both fighters are put on this percent, this many px apart, in
    /// the middle of the stage. Prints the damage of each swing, so a
    /// multi-hit that drops its victim shows.
    #[arg(long, value_name = "GAP")]
    place: Option<f32>,
    /// The percent of `--place`.
    #[arg(long, default_value_t = 30)]
    place_percent: u32,
    /// The training dummy `--place` stands there: a brain profile, such as the
    /// guarding dummy of the select screen.
    #[arg(long, default_value = ambition_demo_smash::SMASH_IDLE_BRAIN)]
    place_dummy: String,
    /// Press jump this many ticks before the verb (0: on the same tick) and
    /// hold it, to see what an attack out of the jump squat does.
    #[arg(long, value_name = "LEAD")]
    with_jump: Option<usize>,
}

/// Put both fighters at rest around the middle of the stage, `gap` apart.
fn place(app: &mut App, gap: f32, percent: u32) {
    use bevy::ecs::system::RunSystemOnce;
    let reset = ambition_demo_smash::training::TrainingReset::at_percent(percent);
    if let Err(problem) = app.world_mut().run_system_once_with(ambition_demo_smash::training::reset_fighters, reset) {
        eprintln!("whiff_drill: the reset did not run: {problem}");
    }
    let platform = ambition_demo_smash::smash_stage(&ambition_demo_smash::smash_pack::PACK.prepared()).world.blocks[0].aabb;
    let middle = (platform.min.x + platform.max.x) * 0.5;
    let world = app.world_mut();
    let mut q = world.query::<(
        Entity,
        &ambition_platformer2d::actor::MatchSeat,
        &ambition_platformer2d::actor::BodyKinematics,
    )>();
    let places: Vec<_> = q
        .iter(world)
        .map(|(body, seat, kin)| {
            let side = if seat.0 == 0 { -0.5 } else { 0.5 };
            (body, ambition_platformer2d::engine_core::Vec2::new(middle + side * gap, platform.min.y - kin.size().y * 0.5))
        })
        .collect();
    for (body, at) in places {
        probe_stage::pin_grounded_at_rest(app, body, at);
    }
}

#[derive(Default)]
struct Swing {
    started: u64,
    active_end_s: f32,
    connected: bool,
    stuffed: bool,
    punished: bool,
    gap_at_end: f32,
    dealt: i32,
    hits: u32,
    /// The move's own clock: hitlag holds it, so ticks do not measure it.
    move_s: f32,
    ticks_since: u32,
}

#[derive(Default)]
struct Tally {
    swings: usize,
    hit: usize,
    stuffed: usize,
    punished: usize,
    missed: usize,
    whiffer_damage: i32,
    cpu_damage: i32,
    miss_gaps: Vec<f32>,
    /// The damage of each swing, and the hits that dealt it.
    dealt: Vec<(i32, u32)>,
}

fn seat_state(app: &mut App, seat: usize) -> Option<(f32, f32, i32, Option<(f32, f32, bool)>)> {
    let world = app.world_mut();
    let mut q = world.query::<(
        &ambition_platformer2d::actor::MatchSeat,
        &ambition_platformer2d::actor::BodyKinematics,
        &ambition_platformer2d::characters::actor::BodyHealth,
        Option<&ambition_platformer2d::combat::moveset::MovePlayback>,
    )>();
    q.iter(world).find(|(at, ..)| at.0 == seat).map(|(_, kin, health, playback)| {
        let move_state = playback.map(|p| {
            let active_end = p
                .spec
                .windows
                .iter()
                .filter(|w| matches!(w.tag, ambition_platformer2d::entity_catalog::WindowTag::Active))
                .map(|w| w.end_s)
                .fold(0.0f32, f32::max);
            (p.t, active_end, p.connected_hit)
        });
        (kin.pos.x, kin.facing, health.damage_taken(), move_state)
    })
}

fn trace_cpu_move(app: &mut App, before_running: bool, tick: u64, took: i32, gap: f32, swing: Option<&Swing>) -> bool {
    use ambition_platformer2d::{actor::MatchSeat, combat::moveset::MovePlayback, engine_core::BodyMotionFacts};
    let world = app.world_mut();
    let mut query = world.query::<(&MatchSeat, &BodyMotionFacts, Option<&MovePlayback>)>();
    let Some((_, motion, playback)) = query.iter(world).find(|(seat, _, _)| seat.0 == 1) else { return false; };
    if let Some(playback) = playback {
        if playback.t <= 1.0 / 60.0 || took > 0 {
            let whiff_age = swing.map(|swing| (tick - swing.started) as f32 / 60.0 - swing.active_end_s);
            eprintln!("  tick {tick}: CPU {:?}, {:.3}s, running before={before_running}, damage={took}, gap={gap:.1}, time since foe active end={whiff_age:?}",
                playback.spec.id, playback.t);
        }
    }
    motion.running
}

/// The controls `tick` ticks after the press began.
fn verb_frame(args: &Args, verb: &move_exercise::Verb, tick: usize, facing: f32) -> ambition_platformer2d::sim::ControlFrame {
    use ambition_platformer2d::sim::ControlButton;
    let Some(lead) = args.with_jump else {
        return verb.frame(tick == 0, facing);
    };
    let mut frame = if (lead..lead + 3).contains(&tick) { verb.frame(tick == lead, facing) } else { Default::default() };
    frame.set_pressed(ControlButton::JUMP, tick == 0);
    frame.set_held(ControlButton::JUMP, tick < 30);
    frame
}

fn trace_bodies(app: &mut App, tick: u64) {
    use ambition_platformer2d::{actor::{BodyKinematics, MatchSeat}, characters::actor::BodyCombat, combat::moveset::MovePlayback};
    let world = app.world_mut();
    let mut query = world.query::<(&MatchSeat, &BodyKinematics, &BodyCombat, Option<&MovePlayback>, &ambition_platformer2d::engine_core::BodyShieldState)>();
    let mut rows: Vec<_> = query.iter(world).collect();
    rows.sort_by_key(|(seat, ..)| seat.0);
    let cells: Vec<String> = rows.iter().map(|(seat, kin, combat, playback, shield)| format!(
        "s{} {:.0},{:.0} v{:.0},{:.0} freeze {:.3} stun {:.3} guard {}/{:.3} {}",
        seat.0, kin.pos.x, kin.pos.y, kin.vel.x, kin.vel.y, combat.hitstop_timer, combat.hitstun_timer, u8::from(shield.active), shield.stun_timer,
        playback.map_or("-".to_string(), |p| format!("{} {:.3}", p.spec.id, p.t)),
    )).collect();
    eprintln!("  tick {tick}: {}", cells.join(" | "));
}

fn main() {
    let args = Args::parse();
    let Some(verb) = move_exercise::verb_named(&args.verb) else {
        eprintln!("whiff_drill: unknown verb '{}'", args.verb);
        std::process::exit(2);
    };
    let mut app = ambition_app::app::build_visible_app(ambition_app::app::VisibleRenderMode::NoWindow, true);
    let timestep = app.world().resource::<bevy::time::Time<bevy::time::Fixed>>().timestep();
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(timestep));
    if args.tactics {
        let text = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../ambition_content/assets/data/fighter_brain_ladder.ron"),
        )
        .expect("the shipped ladder");
        let mut ladder = ambition_platformer2d::characters::brain::fighter::FighterBrainLadder::from_ron(&text)
            .expect("the shipped ladder parses");
        for rung in ladder.rungs_mut() {
            rung.tactics = true;
        }
        use ambition_platformer2d::world::scoped_rules::{DeclaredRules, RulesScope};
        app.world_mut()
            .get_resource_or_insert_with(
                DeclaredRules::<ambition_platformer2d::characters::brain::fighter::FighterBrainLadder>::default,
            )
            .restate(RulesScope::Mode(ambition_demo_smash::SMASH_MODE), Some(ladder));
    }
    for _ in 0..30 {
        app.update();
    }
    let mut roster = ambition_demo_smash::smash_roster(&ambition_demo_smash::smash_pack::PACK.prepared(), [args.whiffer.as_str(), args.cpu.as_str()]);
    roster.participants[0].starting_damage = args.whiffer_damage;
    if let Some(cpu) = roster.participants.get_mut(1) {
        cpu.controller = ambition_platformer2d::versus_match::ControllerBinding::Cpu {
            brain_profile: Some(match args.place {
                Some(_) => args.place_dummy.clone(),
                None => format!("{}_l{}", ambition_demo_smash::SMASH_DUELIST_BRAIN, args.level),
            }),
        };
    }
    app.world_mut().insert_resource(roster);
    app.world_mut()
        .write_message(ShellCommand::GoTo(ShellRouteId::new(ambition_demo_smash::SMASH_GAMEPLAY_ROUTE)));
    let mut live = false;
    for _ in 0..1200 {
        app.update();
        let held = {
            let world = app.world_mut();
            let mut q = world.query_filtered::<
                &ambition_platformer2d::actor::MatchSeat,
                With<ambition_platformer2d::characters::control::ControlHolds>,
            >();
            q.iter(world).count()
        };
        if held == 0
            && move_exercise::seat_character(&mut app, 0).as_deref() == Some(args.whiffer.as_str())
            && move_exercise::seat_character(&mut app, 1).as_deref() == Some(args.cpu.as_str())
        {
            live = true;
            break;
        }
    }
    if !live {
        eprintln!("whiff_drill: the match never went live (is '{}' / '{}' on the smash grid?)", args.whiffer, args.cpu);
        std::process::exit(1);
    }

    let ticks = (args.seconds * 60.0).round() as u64;
    let mut tally = Tally::default();
    let mut swing: Option<Swing> = None;
    let mut press_tick: Option<u64> = None;
    let mut rest = args.rest_ticks;
    let mut last_damage = (args.whiffer_damage, 0);
    let trace_moves = std::env::var_os("AMBITION_MATCH_REPORT_TRACE_MOVES").is_some();
    // `AMBITION_MATCH_REPORT_TRACE_TICKS=1`: both bodies on each tick of a swing.
    let trace_ticks = std::env::var_os("AMBITION_MATCH_REPORT_TRACE_TICKS").is_some();
    let mut cpu_running = false;
    for tick in 0..ticks {
        let (Some(me), Some(cpu)) = (seat_state(&mut app, 0), seat_state(&mut app, 1)) else {
            move_exercise::step(&mut app, Default::default());
            continue;
        };
        let (my_x, my_facing, my_damage, my_move) = me;
        let (cpu_x, _, cpu_damage, _) = cpu;
        let gap = (cpu_x - my_x).abs();
        let took = my_damage - last_damage.0;
        let dealt = cpu_damage - last_damage.1;
        last_damage = (my_damage, cpu_damage);
        tally.whiffer_damage += took.max(0);
        tally.cpu_damage += dealt.max(0);

        if trace_moves {
            cpu_running = trace_cpu_move(&mut app, cpu_running, tick, took, gap, swing.as_ref());
        }

        if trace_ticks && (press_tick.is_some() || swing.is_some()) {
            trace_bodies(&mut app, tick);
        }

        // Classify the swing in flight.
        if let Some(open) = swing.as_mut() {
            match my_move {
                Some((at_s, ..)) => open.move_s = at_s,
                None => open.ticks_since += 1,
            }
            let elapsed_s = open.move_s + open.ticks_since as f32 / 60.0;
            if dealt > 0 {
                open.dealt += dealt;
                open.hits += 1;
            }
            if let Some((_, _, connected)) = my_move {
                open.connected |= connected;
            }
            if took > 0 {
                if elapsed_s <= open.active_end_s {
                    open.stuffed = true;
                } else if !open.connected {
                    open.punished = true;
                }
            }
            let over = open.ticks_since > PUNISH_GRACE_TICKS;
            if over {
                let done = swing.take().expect("open");
                tally.swings += 1;
                tally.dealt.push((done.dealt, done.hits));
                if done.connected {
                    tally.hit += 1;
                } else if done.stuffed {
                    tally.stuffed += 1;
                } else if done.punished {
                    tally.punished += 1;
                } else {
                    tally.missed += 1;
                    tally.miss_gaps.push(done.gap_at_end);
                }
                rest = args.rest_ticks;
            } else if elapsed_s <= open.active_end_s {
                open.gap_at_end = (cpu_x - my_x).abs();
            }
        }

        // Drive seat 0: a press on the cadence, a turn toward the CPU between.
        let toward = (cpu_x - my_x).signum();
        let frame = if let Some(at) = press_tick {
            let n = (tick - at) as usize;
            if n == 1 {
                if let Some((_, active_end, ..)) = my_move {
                    swing = Some(Swing {
                        started: at,
                        active_end_s: active_end,
                        ..Default::default()
                    });
                }
            }
            if n >= 2 + args.with_jump.unwrap_or(0) + if args.with_jump.is_some() { 60 } else { 0 } {
                press_tick = None;
            }
            // One press, released at once: an uncharged swing (the exercise's
            // own schedule holds the button long enough to charge a smash).
            verb_frame(&args, verb, n, my_facing)
        } else if swing.is_none() && my_move.is_none() {
            if toward != 0.0 && toward != my_facing.signum() {
                let mut turn = ambition_platformer2d::sim::ControlFrame::default();
                turn.axis_x = toward * 0.3;
                turn
            } else if rest == 1 && args.place.is_some() {
                place(&mut app, args.place.unwrap_or_default(), args.place_percent);
                rest = 0;
                Default::default()
            } else if rest == 0 && args.press_gap.is_none_or(|limit| gap <= limit) {
                press_tick = Some(tick);
                verb_frame(&args, verb, 0, my_facing)
            } else {
                rest = rest.saturating_sub(1);
                Default::default()
            }
        } else {
            Default::default()
        };
        move_exercise::step(&mut app, frame);
    }

    let whiffs = tally.punished + tally.missed;
    let mut gaps = tally.miss_gaps.clone();
    gaps.sort_by(f32::total_cmp);
    println!(
        "whiff_drill: {} throws {} at {} (rung {}{}), {} s",
        args.whiffer,
        args.verb,
        args.cpu,
        args.level,
        if args.tactics { ", tactics" } else { "" },
        args.seconds
    );
    println!(
        "  swings {}  hit {}  stuffed {}  whiffed {}  punished {} ({}% of whiffs)  unanswered {}",
        tally.swings,
        tally.hit,
        tally.stuffed,
        whiffs,
        tally.punished,
        if whiffs > 0 { 100 * tally.punished / whiffs } else { 0 },
        tally.missed
    );
    println!(
        "  damage: whiffer took {}  cpu took {}  median gap at an unanswered whiff {} px",
        tally.whiffer_damage,
        tally.cpu_damage,
        gaps.get(gaps.len() / 2).map_or("-".to_string(), |g| format!("{g:.0}"))
    );
    if args.place.is_some() {
        let shown: Vec<String> = tally.dealt.iter().map(|(damage, hits)| format!("{damage}/{hits}")).collect();
        println!("  damage/hits of each swing: {}", shown.join(" "));
    }
}
