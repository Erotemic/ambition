//! Where a body lands from a marked takeoff point, by the game's own movement.
//!
//! An author asks whether a ledge is reachable: from the floor of Starlight
//! Heights' east approach, from the foot of the Void Falls shaft. This stands
//! the player at a takeoff point, lets it settle on the floor under it, and
//! jumps for each direction (left, straight up, right) and each length of
//! held jump, from a tap to a full hold, then reports how high it rose and
//! where it came down, or the wall it caught. Every sample runs the real simulation from the same
//! start, so one-way ledges, the underside of solid ledges, ceilings and
//! walls act on the arc as they do in play.
//!
//! The body is the player the room starts with (the default character).
//! World y grows downward; "rise" is how far above the takeoff floor the
//! feet went, and "lands" is where the feet stood when the body next
//! stood on ground.
//!
//! Usage:
//!
//! ```bash
//! cargo run -p ambition_app_tools --features sim --bin jump_reach -- ROOM X,Y
//! cargo run -p ambition_app_tools --features sim --bin jump_reach -- ROOM spawn
//! ```

use ambition_app::rl_sim::TimestepMode;
use ambition_app::rl_sim::{AgentAction, AgentObservation, AmbitionSim, Platformer2dSimHarness, Platformer2dSimHarnessOptions};

/// How long a sample may fly before it is reported as not landing (ticks).
const MAX_AIR_TICKS: u32 = 360;
/// How long the body may take to settle at the takeoff point (ticks).
const SETTLE_TICKS: u32 = 120;
/// The held-jump lengths sampled (ticks at 60 Hz): a tap to a full hold.
const HOLDS: [u32; 6] = [1, 4, 8, 12, 18, 60];

/// How a sample's jump ended.
enum End {
    /// It stood on ground again, its feet here.
    Lands((f32, f32)),
    /// It caught a wall and hangs there, its feet here.
    Clings((f32, f32)),
    /// Neither, within `MAX_AIR_TICKS`.
    Flies,
}

struct Sample {
    dir: f32,
    hold: u32,
    rise: f32,
    end: End,
    air_ticks: u32,
}

fn feet(obs: &AgentObservation) -> (f32, f32) {
    (obs.player_pos.0, obs.player_pos.1 + obs.player_size.1 * 0.5)
}

/// Stand the player at `at` and let it settle; the feet it settles on.
fn settle(sim: &mut Platformer2dSimHarness, at: (f32, f32)) -> Result<(f32, f32), String> {
    sim.teleport_player(at);
    for _ in 0..SETTLE_TICKS {
        let obs = sim.step(AgentAction::default());
        if obs.on_ground && obs.player_vel.1.abs() < 1e-3 {
            return Ok(feet(&obs));
        }
    }
    Err(format!("the body did not come to rest on a floor within {SETTLE_TICKS} ticks of ({}, {})", at.0, at.1))
}

fn jump(sim: &mut Platformer2dSimHarness, at: (f32, f32), dir: f32, hold: u32) -> Result<Sample, String> {
    let takeoff = settle(sim, at)?;
    let mut highest = takeoff.1;
    let mut left_ground = false;
    for tick in 0..MAX_AIR_TICKS {
        let held = tick < hold;
        let action = AgentAction {
            move_x: dir,
            jump: tick == 0,
            jump_held: held,
            jump_released: tick == hold,
            ..AgentAction::default()
        };
        let obs = sim.step(action);
        let (_, y) = feet(&obs);
        highest = highest.min(y);
        left_ground |= !obs.on_ground;
        let end = if left_ground && obs.on_ground {
            End::Lands(feet(&obs))
        } else if obs.wall_clinging {
            End::Clings(feet(&obs))
        } else {
            continue;
        };
        return Ok(Sample { dir, hold, rise: takeoff.1 - highest, end, air_ticks: tick + 1 });
    }
    Ok(Sample { dir, hold, rise: takeoff.1 - highest, end: End::Flies, air_ticks: MAX_AIR_TICKS })
}

fn parse_point(raw: &str) -> Result<(f32, f32), String> {
    let (x, y) = raw.split_once(',').ok_or_else(|| format!("expected X,Y, got {raw:?}"))?;
    Ok((x.trim().parse().map_err(|_| format!("bad x in {raw:?}"))?, y.trim().parse().map_err(|_| format!("bad y in {raw:?}"))?))
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [room, point] = args.as_slice() else {
        return Err("usage: jump_reach ROOM X,Y|spawn".into());
    };
    let mut sim = Platformer2dSimHarness::new_with_options(
        Platformer2dSimHarnessOptions::default()
            .with_timestep(TimestepMode::fixed_60hz())
            .with_required_start_room(room.as_str()),
    )?;
    // `spawn` is the room's spawn point.
    let at = if point == "spawn" { sim.observation().world_spawn } else { parse_point(point)? };
    let takeoff = settle(&mut sim, at)?;
    let size = sim.observation().player_size;
    println!("room {room}: takeoff feet at ({:.0}, {:.0}), body {:.0}x{:.0}", takeoff.0, takeoff.1, size.0, size.1);
    println!("{:>5} {:>5} {:>7} {:>7} {:>14} {:>8} {:>8} {:>5}", "dir", "hold", "rise", "ends", "feet at", "dx", "dy", "air");
    for dir in [-1.0, 0.0, 1.0] {
        for hold in HOLDS {
            let sample = jump(&mut sim, at, dir, hold)?;
            let way = match sample.dir { d if d < 0.0 => "left", d if d > 0.0 => "right", _ => "up" };
            let (ends, at) = match sample.end {
                End::Lands(at) => ("lands", Some(at)),
                End::Clings(at) => ("clings", Some(at)),
                End::Flies => ("flies", None),
            };
            match at {
                Some((x, y)) => println!(
                    "{way:>5} {:>5} {:>7.1} {ends:>7} {:>14} {:>8.1} {:>8.1} {:>5}",
                    sample.hold, sample.rise, format!("({x:.0}, {y:.0})"), x - takeoff.0, takeoff.1 - y, sample.air_ticks
                ),
                None => println!("{way:>5} {:>5} {:>7.1} {ends:>7}", sample.hold, sample.rise),
            }
        }
    }
    println!("dy > 0: the feet ended above the takeoff floor (a ledge reached, or a wall caught that high); hold is in ticks of 60 Hz.");
    Ok(())
}
