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
//! The body is the player the room starts with, or the character named by
//! `--character`, which it wears through combat's `wear_look` (the one
//! change of a worn look) before the first sample.
//!
//! `--to X,Y` searches for a route of such jumps from the takeoff to the
//! feet point X,Y (within 48 px), and `--to exit` for one out of the room by
//! any of its exits: each landing is a new takeoff (the landing nearest a
//! point goal first; breadth first for an exit), up to `--max-stops`
//! distinct landings. It prints the shortest route found, or
//! the highest landing reached when none arrives. A jump that crosses out of
//! the room ends its sample there, and the next starts in the room again.
//! A jump that catches a wall is tried again with a wall jump from it (each
//! side, a short and a full hold), so a route can climb a shaft by its walls.
//!
//! `ladders` in place of the point climbs each ladder of the room from its
//! foot and from its top with the real controls, and says where the body
//! stopped: at the far end, or short of it (a one-way surface across the
//! ladder, a ceiling, no floor to step onto).
//!
//! `--svg OUT` draws the room (solids grey, one-way decks blue, hazards red,
//! ladders brown) with every sampled arc over it, coloured by direction
//! (left amber, up pink, right green), or with every ladder climb.
//! World y grows downward; "rise" is how far above the takeoff floor the
//! feet went, and "lands" is where the feet stood when the body next
//! stood on ground.
//!
//! Usage:
//!
//! ```bash
//! cargo run -p ambition_app_tools --features sim --bin jump_reach -- ROOM X,Y
//! cargo run -p ambition_app_tools --features sim --bin jump_reach -- ROOM spawn
//! cargo run -p ambition_app_tools --features sim --bin jump_reach -- ROOM spawn --character mary_o
//! cargo run -p ambition_app_tools --features sim --bin jump_reach -- ROOM spawn --to 900,400
//! cargo run -p ambition_app_tools --features sim --bin jump_reach -- ROOM ladders
//! cargo run -p ambition_app_tools --features sim --bin jump_reach -- ROOM spawn --svg arcs.svg
//! ```

use ambition_app::rl_sim::TimestepMode;
use ambition_app::rl_sim::{AgentAction, AgentObservation, AmbitionSim, Platformer2dSimHarness, Platformer2dSimHarnessOptions};

/// How long a sample may fly before it is reported as not landing (ticks).
const MAX_AIR_TICKS: u32 = 360;
/// How long the body may take to settle at the takeoff point (ticks).
const SETTLE_TICKS: u32 = 120;
/// The held-jump lengths sampled (ticks at 60 Hz): a tap to a full hold.
const HOLDS: [u32; 6] = [1, 4, 8, 12, 18, 60];

/// How near the target feet point a landing counts as arriving (px).
const ARRIVE_RADIUS: f32 = 48.0;
/// Landings closer than this are one stop of a route search (px).
const STOP_GRID: f32 = 16.0;

/// How a sample's jump ended.
enum End {
    /// It stood on ground again, its feet here.
    Lands((f32, f32)),
    /// It caught a wall and hangs there, its feet here.
    Clings((f32, f32)),
    /// It crossed out of the room, into this one.
    Leaves(String),
    /// None of these, within `MAX_AIR_TICKS`.
    Flies,
}

/// What every sample starts from: the room, and the look the body wears.
struct Setup {
    room: String,
    character: Option<String>,
}

impl Setup {
    /// A simulation in the room, its body wearing the look.
    fn build(&self) -> Result<Platformer2dSimHarness, String> {
        let mut sim = Platformer2dSimHarness::new_with_options(
            Platformer2dSimHarnessOptions::default()
                .with_timestep(TimestepMode::fixed_60hz())
                .with_required_start_room(self.room.as_str()),
        )?;
        if let Some(character) = &self.character {
            wear(&mut sim, character)?;
        }
        Ok(sim)
    }
}

/// One jump: its direction and hold, and the wall jump taken from the
/// wall it catches, if any (the wall jump's direction and hold).
#[derive(Clone, Copy)]
struct Move {
    dir: f32,
    hold: u32,
    wall: Option<(f32, u32)>,
}

impl Move {
    fn describe(self) -> String {
        let first = format!("{:>5}, hold {:>2}", way(self.dir), self.hold);
        match self.wall {
            Some((dir, hold)) => format!("{first}, from the wall jump {}, hold {hold}", way(dir)),
            None => first,
        }
    }
}

/// The wall jumps tried from a caught wall: each side, a short and a full hold.
const WALL_JUMPS: [(f32, u32); 4] = [(-1.0, 8), (-1.0, 60), (1.0, 8), (1.0, 60)];

struct Sample {
    dir: f32,
    hold: u32,
    wall: Option<(f32, u32)>,
    rise: f32,
    end: End,
    air_ticks: u32,
    /// The feet at the takeoff and at each tick after it.
    path: Vec<(f32, f32)>,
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

fn jump(sim: &mut Platformer2dSimHarness, setup: &Setup, at: (f32, f32), dir: f32, hold: u32) -> Result<Sample, String> {
    jump_move(sim, setup, at, Move { dir, hold, wall: None })
}

/// Run `step` from `at`: the jump, and when it catches a wall and the move
/// has a wall jump, that jump from the wall; how it ended.
fn jump_move(sim: &mut Platformer2dSimHarness, setup: &Setup, at: (f32, f32), step: Move) -> Result<Sample, String> {
    let Move { dir, hold, wall } = step;
    let takeoff = settle(sim, at)?;
    let mut highest = takeoff.1;
    let mut left_ground = false;
    let mut path = vec![takeoff];
    // The tick the wall jump began, once it has.
    let mut walled: Option<u32> = None;
    for tick in 0..MAX_AIR_TICKS {
        let action = match (walled, wall) {
            (Some(start), Some((wall_dir, wall_hold))) => {
                let t = tick - start;
                AgentAction {
                    move_x: wall_dir,
                    jump: t == 0,
                    jump_held: t < wall_hold,
                    jump_released: t == wall_hold,
                    ..AgentAction::default()
                }
            }
            _ => AgentAction {
                move_x: dir,
                jump: tick == 0,
                jump_held: tick < hold,
                jump_released: tick == hold,
                ..AgentAction::default()
            },
        };
        let obs = sim.step(action);
        let (_, y) = feet(&obs);
        highest = highest.min(y);
        if obs.active_room == setup.room {
            path.push(feet(&obs));
        }
        left_ground |= !obs.on_ground;
        if obs.active_room != setup.room {
            // A crossing: the next sample starts again in the room.
            let to = obs.active_room.clone();
            *sim = setup.build()?;
            return Ok(Sample { dir, hold, wall, rise: takeoff.1 - highest, end: End::Leaves(to), air_ticks: tick + 1, path });
        }
        let end = if left_ground && obs.on_ground {
            End::Lands(feet(&obs))
        } else if obs.wall_clinging && wall.is_some() && walled.is_none() {
            walled = Some(tick + 1);
            continue;
        } else if obs.wall_clinging && walled.is_none_or(|start| tick > start + 2) {
            End::Clings(feet(&obs))
        } else {
            continue;
        };
        return Ok(Sample { dir, hold, wall, rise: takeoff.1 - highest, end, air_ticks: tick + 1, path });
    }
    Ok(Sample { dir, hold, wall, rise: takeoff.1 - highest, end: End::Flies, air_ticks: MAX_AIR_TICKS, path })
}

/// Put the look `id` on the primary player through combat's wear, then let
/// its template apply and its arrival beat end.
fn wear(sim: &mut Platformer2dSimHarness, id: &str) -> Result<(), String> {
    use ambition_platformer2d::characters::actor::{CharacterForm, RecharacterizeBody, WornSkin};
    use ambition_platformer2d::platformer::markers::PrimaryPlayerOnly;
    use bevy::ecs::system::RunSystemOnce;
    use bevy::prelude::*;

    let look = ambition_platformer2d::entity_catalog::CharacterId::new(id);
    let worn = sim
        .world_mut()
        .run_system_once(
            move |mut commands: Commands,
                  cast: ambition_platformer2d::characters::prepared::SessionCast,
                  sprites: Res<ambition_platformer2d::sprite_sheet::SpriteContent>,
                  authored: Option<Res<ambition_platformer2d::character::AuthoredSheets>>,
                  mut bodies: Query<(Entity, &mut CharacterForm, Option<&WornSkin>), PrimaryPlayerOnly>| {
                let (body, mut form, skin) = bodies.single_mut().map_err(|_| "the room has no primary player".to_string())?;
                ambition_platformer2d::combat::wear::wear_look(&mut commands, body, &look, cast.get(), &sprites, authored.as_deref(), &mut form, skin)
                    .map_err(|refusal| refusal.to_string())
            },
        )
        .map_err(|error| format!("could not run the wear: {error}"))?;
    worn?;
    for _ in 0..240 {
        sim.step(AgentAction::default());
        let world = sim.world_mut();
        let mut busy = world.query_filtered::<(Has<RecharacterizeBody>, Has<ambition_platformer2d::combat::transform_beat::TransformBeat>), PrimaryPlayerOnly>();
        if busy.iter(world).all(|(pending, beat)| !pending && !beat) {
            return Ok(());
        }
    }
    Err(format!("`{id}` was put on, and its change did not finish within 240 ticks"))
}

/// Every jump of the sample grid from `at`: each direction and hold.
fn fan(sim: &mut Platformer2dSimHarness, setup: &Setup, at: (f32, f32)) -> Result<Vec<Sample>, String> {
    let mut samples = Vec::new();
    for dir in [-1.0, 0.0, 1.0] {
        for hold in HOLDS {
            samples.push(jump(sim, setup, at, dir, hold)?);
        }
    }
    Ok(samples)
}

fn way(dir: f32) -> &'static str {
    match dir {
        d if d < 0.0 => "left",
        d if d > 0.0 => "right",
        _ => "up",
    }
}

/// Where a route search goes: a feet point, or out of the room by any exit.
enum Goal {
    Point((f32, f32)),
    Exit,
}

fn route(sim: &mut Platformer2dSimHarness, setup: &Setup, start: (f32, f32), goal: Goal, max_stops: usize, half_height: f32, svg: Option<&str>) -> Result<(), String> {
    let key = |feet: (f32, f32)| ((feet.0 / STOP_GRID).round() as i32, (feet.1 / STOP_GRID).round() as i32);
    let first = settle(sim, start)?;
    // Each stop: its feet, and the stop and jump it was reached by.
    let mut stops: Vec<((f32, f32), Option<(usize, Move)>)> = vec![(first, None)];
    // The feet along the jump that reached each stop.
    let mut stop_paths: Vec<Vec<(f32, f32)>> = vec![Vec::new()];
    let mut seen = std::collections::HashSet::from([key(first)]);
    let mut next = 0;
    let arrived = |feet: (f32, f32)| match goal {
        Goal::Point(to) => ((feet.0 - to.0).powi(2) + (feet.1 - to.1).powi(2)).sqrt() <= ARRIVE_RADIUS,
        Goal::Exit => false,
    };
    // The room a crossing jump reached, for an exit goal.
    let mut exit_to = None;
    let mut found = arrived(first).then_some(0);
    let mut expanded = vec![false; 1];
    'search: while found.is_none() && stops.len() < max_stops {
        // A point goal expands the landing nearest it first (a shaft of
        // decks is climbed, not every floor spot tried); an exit goal goes
        // breadth first, as an exit may be any way out.
        expanded.resize(stops.len(), false);
        let pick = match goal {
            Goal::Point(to) => (0..stops.len())
                .filter(|&i| !expanded[i])
                .min_by(|&a, &b| {
                    let d = |i: usize| (stops[i].0 .0 - to.0).powi(2) + (stops[i].0 .1 - to.1).powi(2);
                    d(a).total_cmp(&d(b))
                }),
            Goal::Exit => (next < stops.len()).then_some(next),
        };
        let Some(pick) = pick else { break };
        next = pick;
        expanded[pick] = true;
        let (feet, _) = stops[next];
        let takeoff = (feet.0, feet.1 - half_height - 1.0);
        let mut samples = fan(sim, setup, takeoff)?;
        // From each wall a jump catches, the wall jumps off it.
        let caught: Vec<(f32, u32)> = samples.iter().filter(|s| matches!(s.end, End::Clings(_))).map(|s| (s.dir, s.hold)).collect();
        for (dir, hold) in caught {
            for wall in WALL_JUMPS {
                samples.push(jump_move(sim, setup, takeoff, Move { dir, hold, wall: Some(wall) })?);
            }
        }
        for sample in samples {
            let step = Move { dir: sample.dir, hold: sample.hold, wall: sample.wall };
            let landing = match sample.end {
                End::Lands(landing) => landing,
                End::Leaves(room) if matches!(goal, Goal::Exit) => {
                    stops.push((feet, Some((next, step))));
                    stop_paths.push(sample.path.clone());
                    exit_to = Some(room);
                    found = Some(stops.len() - 1);
                    break 'search;
                }
                _ => continue,
            };
            if !seen.insert(key(landing)) {
                continue;
            }
            stops.push((landing, Some((next, step))));
            stop_paths.push(sample.path.clone());
            if arrived(landing) {
                found = Some(stops.len() - 1);
                break 'search;
            }
        }
        next += 1;
    }
    let goal_name = match goal {
        Goal::Point(to) => format!("({:.0}, {:.0})", to.0, to.1),
        Goal::Exit => "an exit".to_string(),
    };
    let picture = svg.map(|_| room_picture(sim));
    let Some(end) = found else {
        let best = stops.iter().map(|(feet, _)| *feet).min_by(|a, b| a.1.total_cmp(&b.1)).unwrap_or(first);
        println!(
            "no route to {goal_name} within {} stops; the highest landing reached is ({:.0}, {:.0})",
            stops.len(), best.0, best.1
        );
        if let (Some(out), Some(picture)) = (svg, &picture) {
            let paths: Vec<_> = stop_paths.iter().skip(1).map(|p| ("#5c6370", p.clone())).collect();
            let mut marks: Vec<_> = vec![("#ffffff", first, "start".to_string()), ("#ff5555", best, "highest".to_string())];
            if let Goal::Point(to) = goal {
                marks.push(("#e86fd6", to, "goal".to_string()));
            }
            write_svg(out, picture, &paths, &marks)?;
            println!("drawn: {out} (every jump tried, grey)");
        }
        return Ok(());
    };
    let mut path = Vec::new();
    let mut at = end;
    let mut drawn = Vec::new();
    while let (feet, Some((from, step))) = stops[at] {
        path.push((feet, step));
        drawn.push(("#3ec7a0", stop_paths[at].clone()));
        at = from;
    }
    if let (Some(out), Some(picture)) = (svg, &picture) {
        write_svg(out, picture, &drawn, &[("#ffffff", first, "start".to_string())])?;
        println!("drawn: {out} (the route, green)");
    }
    path.reverse();
    println!("route to {goal_name} in {} jumps ({} stops searched):", path.len(), stops.len());
    println!("  from ({:.0}, {:.0})", first.0, first.1);
    let last = path.len();
    for (index, (feet, step)) in path.into_iter().enumerate() {
        match (&exit_to, index + 1 == last) {
            (Some(room), true) => println!("  {} -> out of the room into {room}", step.describe()),
            _ => println!("  {} -> ({:.0}, {:.0})", step.describe(), feet.0, feet.1),
        }
    }
    Ok(())
}

/// The ladders of the room the body is in, as (left, top, right, bottom).
fn room_ladders(sim: &mut Platformer2dSimHarness) -> Vec<(f32, f32, f32, f32)> {
    use ambition_platformer2d::engine_core::{AabbExt, ClimbableKind, RoomGeometry};
    let world = sim.world_mut();
    let mut rooms = world.query::<&RoomGeometry>();
    let mut ladders: Vec<_> = rooms
        .iter(world)
        .flat_map(|geometry| geometry.0.climbable_regions.iter())
        .filter(|region| region.kind == ClimbableKind::Ladder)
        .map(|region| (region.aabb.left(), region.aabb.top(), region.aabb.right(), region.aabb.bottom()))
        .collect();
    ladders.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    ladders
}

/// Hold `move_y` (one press, then held) from where the body is until it
/// stops moving or leaves the ladder after climbing; its last observation.
/// Down starts with Jump on its first tick: a grounded Down is a crouch, and
/// Down+Jump is the gesture that takes a body off a ladder top onto the
/// ladder (`body_mode::mechanics`, the climb initiator).
fn climb(sim: &mut Platformer2dSimHarness, move_y: f32) -> (AgentObservation, Vec<(f32, f32)>) {
    let press = AgentAction { move_y, up_pressed: move_y < 0.0, down_pressed: move_y > 0.0, jump: move_y > 0.0, ..AgentAction::default() };
    let mut obs = sim.step(press);
    let mut path = vec![feet(&obs)];
    let mut climbed = false;
    let mut still = 0;
    for _ in 0..900 {
        let before = obs.player_pos;
        obs = sim.step(AgentAction { move_y, ..AgentAction::default() });
        path.push(feet(&obs));
        climbed |= obs.body_mode == "Climbing";
        let moved = (obs.player_pos.0 - before.0).abs() + (obs.player_pos.1 - before.1).abs() > 0.05;
        still = if moved { 0 } else { still + 1 };
        if still >= 20 || (climbed && obs.body_mode != "Climbing" && obs.on_ground) {
            break;
        }
    }
    (obs, path)
}

/// Climb each ladder of the room from its foot and from its top, and say
/// where the body ends: on the floor at the far end, or stopped short.
fn ladders(sim: &mut Platformer2dSimHarness, setup: &Setup, half_height: f32, svg: Option<&str>) -> Result<(), String> {
    let ladders = room_ladders(sim);
    let mut picture = svg.map(|_| room_picture(sim));
    let size = sim.observation().player_size;
    // The body's box where it stood to take the ladder and where it ended:
    // the space it needs to enter and to leave at each end.
    let body_box = |(x, feet): (f32, f32)| (x - size.0 * 0.5, feet - size.1, x + size.0 * 0.5, feet);
    let mut paths: Vec<(&str, Vec<(f32, f32)>)> = Vec::new();
    let mut marks: Vec<(&str, (f32, f32), String)> = Vec::new();
    println!("{} ladder(s); feet y grows downward", ladders.len());
    for (left, top, right, bottom) in ladders {
        let x = (left + right) * 0.5;
        println!("ladder x={left:.0}..{right:.0} y={top:.0}..{bottom:.0}");
        for (way, from_y, move_y, goal) in [("up", bottom, -1.0, top), ("down", top, 1.0, bottom)] {
            sim.teleport_player((x, from_y - half_height - 1.0));
            for _ in 0..30 {
                sim.step(AgentAction::default());
            }
            let settled = sim.observation();
            if settled.active_room != setup.room {
                println!("  {way:>4}: the body standing there crossed into {} before climbing (an exit zone at that end)", settled.active_room);
                *sim = setup.build()?;
                continue;
            }
            let start = feet(&settled);
            let (end, path) = climb(sim, move_y);
            let at = feet(&end);
            let short = if move_y < 0.0 { at.1 - goal } else { goal - at.1 };
            let end_name = if move_y < 0.0 { "top" } else { "bottom" };
            let moved = (at.0 - start.0).abs() + (at.1 - start.1).abs();
            let verdict = if end.active_room != setup.room {
                format!("leaves the room into {}", end.active_room)
            } else if short <= 8.0 {
                format!("reaches the {end_name} end")
            } else if short <= 24.0 && end.on_ground {
                format!("stands on the floor {short:.0} px from the {end_name} end")
            } else if moved < 1.0 {
                "does not move: the ladder is not taken from here".to_string()
            } else if end.on_ground {
                format!("stands on something {short:.0} px short of the {end_name} end")
            } else {
                format!("stops {short:.0} px short")
            };
            println!(
                "  {way:>4}: from feet ({:.0}, {:.0}) to ({:.0}, {:.0}), {}, {}: {verdict}",
                start.0, start.1, at.0, at.1, end.body_mode, if end.on_ground { "on ground" } else { "not on ground" },
            );
            if end.active_room == setup.room {
                let colour = if move_y < 0.0 { "#3ec7a0" } else { "#f0b429" };
                if short > 8.0 {
                    marks.push(("#ff5555", at, format!("{way} stops")));
                }
                if let Some(picture) = picture.as_mut() {
                    picture.outlines.push(("#ffffff", body_box(start)));
                    picture.outlines.push((if short > 8.0 { "#ff5555" } else { colour }, body_box(at)));
                }
                paths.push((colour, path));
            } else {
                *sim = setup.build()?;
            }
        }
    }
    if let (Some(out), Some(picture)) = (svg, picture) {
        write_svg(out, &picture, &paths, &marks)?;
        println!("drawn: {out} (up green, down amber, a stop short in red; boxes: the body where it took the ladder, white, and where it ended)");
    }
    Ok(())
}

/// The room as an SVG drawing: its size, and its blocks and ladders by kind.
struct Picture {
    size: (f32, f32),
    shapes: Vec<(&'static str, (f32, f32, f32, f32))>,
    /// Unfilled boxes drawn over the room (a body's space), as shapes are.
    outlines: Vec<(&'static str, (f32, f32, f32, f32))>,
}

/// What the room the body is in looks like to a picture: solids, one-way
/// decks, hazards and ladders, as (left, top, right, bottom).
fn room_picture(sim: &mut Platformer2dSimHarness) -> Picture {
    use ambition_platformer2d::engine_core::{AabbExt, BlockKind, ClimbableKind, RoomGeometry};
    let world = sim.world_mut();
    let mut rooms = world.query::<&RoomGeometry>();
    let mut picture = Picture { size: (0.0, 0.0), shapes: Vec::new(), outlines: Vec::new() };
    for geometry in rooms.iter(world) {
        let room = &geometry.0;
        picture.size = (room.size.x, room.size.y);
        for block in room.blocks.iter() {
            let colour = match block.kind {
                BlockKind::Solid => "#7c808a",
                BlockKind::OneWay => "#4678d2",
                BlockKind::Hazard => "#d24646",
                _ => continue,
            };
            picture.shapes.push((colour, (block.aabb.left(), block.aabb.top(), block.aabb.right(), block.aabb.bottom())));
        }
        for region in room.climbable_regions.iter().filter(|r| r.kind == ClimbableKind::Ladder) {
            picture.shapes.push(("#b07a3a", (region.aabb.left(), region.aabb.top(), region.aabb.right(), region.aabb.bottom())));
        }
    }
    picture
}

/// Write `picture` with each line of `paths` (its colour and points) and
/// each mark (a colour, a point and a label) over it, to `out`.
fn write_svg(out: &str, picture: &Picture, paths: &[(&str, Vec<(f32, f32)>)], marks: &[(&str, (f32, f32), String)]) -> Result<(), String> {
    use std::fmt::Write as _;
    let (w, h) = picture.size;
    let mut svg = String::new();
    let _ = writeln!(svg, r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" width="{w}" height="{h}">"#);
    let _ = writeln!(svg, r##"<rect x="0" y="0" width="{w}" height="{h}" fill="#15161a"/>"##);
    for (colour, (l, t, r, b)) in &picture.shapes {
        let _ = writeln!(svg, r#"<rect x="{l}" y="{t}" width="{}" height="{}" fill="{colour}" fill-opacity="0.85"/>"#, r - l, b - t);
    }
    for (colour, (l, t, r, b)) in &picture.outlines {
        let _ = writeln!(svg, r#"<rect x="{l}" y="{t}" width="{}" height="{}" fill="none" stroke="{colour}" stroke-width="1.5"/>"#, r - l, b - t);
    }
    for (colour, points) in paths {
        let line: Vec<String> = points.iter().map(|(x, y)| format!("{x:.1},{y:.1}")).collect();
        let _ = writeln!(svg, r#"<polyline points="{}" fill="none" stroke="{colour}" stroke-width="2" stroke-opacity="0.9"/>"#, line.join(" "));
    }
    for (colour, (x, y), label) in marks {
        let _ = writeln!(svg, r#"<circle cx="{x}" cy="{y}" r="5" fill="{colour}"/><text x="{}" y="{}" fill="{colour}" font-size="14" font-family="monospace">{label}</text>"#, x + 7.0, y - 7.0);
    }
    svg.push_str("</svg>\n");
    std::fs::write(out, svg).map_err(|error| format!("could not write {out}: {error}"))
}

/// The colour of a jump by its direction.
fn arc_colour(dir: f32) -> &'static str {
    match dir {
        d if d < 0.0 => "#f0b429",
        d if d > 0.0 => "#3ec7a0",
        _ => "#e86fd6",
    }
}

fn parse_point(raw: &str) -> Result<(f32, f32), String> {
    let (x, y) = raw.split_once(',').ok_or_else(|| format!("expected X,Y, got {raw:?}"))?;
    Ok((x.trim().parse().map_err(|_| format!("bad x in {raw:?}"))?, y.trim().parse().map_err(|_| format!("bad y in {raw:?}"))?))
}

fn main() -> Result<(), String> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let mut flag = |name: &str| -> Option<String> {
        let at = args.iter().position(|arg| arg == name)?;
        let value = args.get(at + 1).cloned();
        args.drain(at..(at + 2).min(args.len()));
        value
    };
    let character = flag("--character");
    let to = flag("--to");
    let svg = flag("--svg");
    let max_stops = flag("--max-stops").map(|raw| raw.parse::<usize>().map_err(|_| format!("bad --max-stops {raw:?}"))).transpose()?.unwrap_or(24);
    let [room, point] = args.as_slice() else {
        return Err("usage: jump_reach ROOM X,Y|spawn|ladders [--character ID] [--to X,Y|exit [--max-stops N]] [--svg OUT]".into());
    };
    let setup = Setup { room: room.clone(), character: character.clone() };
    let mut sim = setup.build()?;
    if point == "ladders" {
        let half_height = sim.observation().player_size.1 * 0.5;
        println!("room {room}: {}", character.as_deref().unwrap_or("the room's starting body"));
        return ladders(&mut sim, &setup, half_height, svg.as_deref());
    }
    // `spawn` is the room's spawn point.
    let at = if point == "spawn" { sim.observation().world_spawn } else { parse_point(point)? };
    let takeoff = settle(&mut sim, at)?;
    let size = sim.observation().player_size;
    let who = character.as_deref().unwrap_or("the room's starting body");
    println!("room {room}: {who}, takeoff feet at ({:.0}, {:.0}), body {:.0}x{:.0}", takeoff.0, takeoff.1, size.0, size.1);
    if let Some(to) = to {
        let goal = if to == "exit" { Goal::Exit } else { Goal::Point(parse_point(&to)?) };
        return route(&mut sim, &setup, at, goal, max_stops, size.1 * 0.5, svg.as_deref());
    }
    println!("{:>5} {:>5} {:>7} {:>7} {:>14} {:>8} {:>8} {:>5}", "dir", "hold", "rise", "ends", "feet at", "dx", "dy", "air");
    let samples = fan(&mut sim, &setup, at)?;
    if let Some(out) = &svg {
        let picture = room_picture(&mut sim);
        let paths: Vec<_> = samples.iter().map(|s| (arc_colour(s.dir), s.path.clone())).collect();
        let marks = vec![("#ffffff", takeoff, "takeoff".to_string())];
        write_svg(out, &picture, &paths, &marks)?;
        println!("drawn: {out}");
    }
    for sample in samples {
        let way = way(sample.dir);
        let (ends, at) = match sample.end {
            End::Lands(at) => ("lands", Some(at)),
            End::Clings(at) => ("clings", Some(at)),
            End::Flies => ("flies", None),
            End::Leaves(ref room) => {
                println!("{way:>5} {:>5} {:>7.1} {:>7} into {room}", sample.hold, sample.rise, "leaves");
                continue;
            }
        };
        match at {
            Some((x, y)) => println!(
                "{way:>5} {:>5} {:>7.1} {ends:>7} {:>14} {:>8.1} {:>8.1} {:>5}",
                sample.hold, sample.rise, format!("({x:.0}, {y:.0})"), x - takeoff.0, takeoff.1 - y, sample.air_ticks
            ),
            None => println!("{way:>5} {:>5} {:>7.1} {ends:>7}", sample.hold, sample.rise),
        }
    }
    println!("dy > 0: the feet ended above the takeoff floor (a ledge reached, or a wall caught that high); hold is in ticks of 60 Hz.");
    Ok(())
}
