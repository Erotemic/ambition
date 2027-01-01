//! Command-line tools for the mounted game.
use ambition_platformer2d::{
    app::{enable_manual_stepping, finish_stepped_app, host_status, HostStatus, PlatformerApp},
    capture::{
        install_capture_cameras, name_capture_quality_profile, request_capture,
        setup_capture_target, CaptureProgress, CaptureSettings, CaptureTarget,
    },
    extension::inspect,
    platformer::lifecycle::session_world_component,
    sim::SimTick,
    world::rooms::RoomSet,
};
use bevy::prelude::*;
use std::path::PathBuf;

const HELP: &str = "Game options
  --room ID             Start in this room
  --as CHARACTER        Start with this character
  --headless-ticks N    Run the simulation without a window
  --geometry [ROOM]     Show the blocks and exits of one room or all rooms
  --describe            Show the active extensions and their state
  --capture OUT.png     Draw one frame without a window
  --ticks N             Advance before capture or inspection
  --size WxH            Set the capture size in pixels";

#[derive(Default)]
struct Options {
    room: Option<String>,
    character: Option<String>,
    geometry: Option<Option<String>>,
    describe: bool,
    headless: bool,
    capture: Option<PathBuf>,
    size: Option<UVec2>,
    ticks: Option<u32>,
}

impl Options {
    fn parse(args: impl Iterator<Item = String>) -> Result<Self, String> {
        let mut args = args.peekable();
        let mut options = Self::default();
        while let Some(flag) = args.next() {
            let mut value = || {
                args.next_if(|s| !s.starts_with("--"))
                    .ok_or_else(|| format!("{flag} needs a value"))
            };
            match flag.as_str() {
                "--room" => options.room = Some(value()?),
                "--as" => options.character = Some(value()?),
                "--geometry" => options.geometry = Some(value().ok()),
                "--describe" => options.describe = true,
                "--capture" => options.capture = Some(value()?.into()),
                "--ticks" | "--headless-ticks" => {
                    if options.ticks.is_some() {
                        return Err("Give the tick count once".into());
                    }
                    options.headless = flag == "--headless-ticks";
                    options.ticks = Some(
                        value()?
                            .parse()
                            .map_err(|_| format!("{flag} needs a whole number"))?,
                    );
                }
                "--size" => {
                    let size = value()?;
                    let (w, h) = size
                        .split_once(['x', 'X'])
                        .and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)))
                        .filter(|&(w, h)| w > 0 && h > 0)
                        .ok_or_else(|| {
                            format!("Expected a positive size such as 1280x720, got {size:?}")
                        })?;
                    options.size = Some(UVec2::new(w, h));
                }
                _ => return Err(format!("Unknown option {flag:?}\n{HELP}")),
            }
        }
        if options.capture.is_none() && options.size.is_some() {
            return Err("--size needs --capture".into());
        }
        if options.capture.is_some() && options.headless {
            return Err("Use --ticks with --capture".into());
        }
        Ok(options)
    }
}

fn geometry(world: &World, only: Option<&str>) -> Result<(), String> {
    let set = session_world_component::<RoomSet>(world).ok_or("The session has no room catalog")?;
    let mut found = false;
    for room in set
        .rooms()
        .iter()
        .filter(|room| only.is_none_or(|id| room.id == id))
    {
        found = true;
        let map = &room.world;
        println!("{}  size {}  spawn {}", room.id, map.size, map.spawn);
        for block in map.blocks.iter() {
            println!("  block {} {:?} {:?}", block.name, block.kind, block.aabb);
        }
        for exit in &room.loading_zones {
            println!("  exit {} {:?} {:?}", exit.id, exit.activation, exit.aabb);
        }
    }
    if !found {
        return Err(format!(
            "No matching room. Available rooms: {:?}",
            set.rooms().iter().map(|r| &r.id).collect::<Vec<_>>()
        ));
    }
    Ok(())
}

fn capture(app: &mut App) -> Result<(), String> {
    app.world_mut()
        .run_system_cached(
            |mut commands: Commands,
             target: Res<CaptureTarget>,
             mut progress: ResMut<CaptureProgress>| {
                request_capture(&mut commands, &target, &mut progress);
            },
        )
        .map_err(|error| error.to_string())?;
    for _ in 0..120 {
        app.update();
        match app.world().resource::<CaptureProgress>() {
            CaptureProgress::Written => return Ok(()),
            CaptureProgress::Failed => break,
            _ => {}
        }
    }
    Err("Could not write the picture".into())
}

pub fn run(mut game: PlatformerApp, args: impl Iterator<Item = String>) -> Result<(), String> {
    let args: Vec<_> = args.collect();
    if args.iter().any(|arg| arg == "--help" || arg == "-h") {
        println!("{HELP}");
        return Ok(());
    }
    let opts = Options::parse(args.into_iter())?;
    if opts.room.is_some() || opts.character.is_some() {
        game = game.start_gameplay(opts.room, opts.character);
    }
    let Some(ticks) = opts.ticks.or_else(|| {
        if opts.capture.is_some() {
            Some(60)
        } else if opts.geometry.is_some() || opts.describe {
            Some(0)
        } else {
            None
        }
    }) else {
        game.run();
        return Ok(());
    };
    let mut app = if let Some(output) = &opts.capture {
        name_capture_quality_profile();
        let mut app = game
            .offscreen()
            .try_build()
            .map_err(|error| error.to_string())?;
        app.insert_resource(CaptureSettings {
            output: output.clone(),
            size: opts.size.unwrap_or(UVec2::new(1280, 720)),
            include_ui: true,
        })
        .init_resource::<CaptureProgress>()
        .add_systems(Startup, setup_capture_target);
        install_capture_cameras(&mut app);
        app
    } else {
        game.into_headless()
            .try_build()
            .map_err(|error| error.to_string())?
    };
    finish_stepped_app(&mut app);
    enable_manual_stepping(&mut app);
    for _ in 0..600 {
        app.update();
        match host_status(&app) {
            HostStatus::Refused { reasons } => return Err(reasons.join("\n")),
            status if status.is_running() => break,
            _ => {}
        }
    }
    if !host_status(&app).is_running() {
        return Err(format!("The game did not start: {:?}", host_status(&app)));
    }
    for _ in 0..ticks {
        app.update();
    }
    if let Some(room) = opts.geometry {
        geometry(app.world(), room.as_deref())?;
    }
    if opts.describe {
        print!("{}", inspect::describe_composition(app.world()));
        print!("{}", inspect::describe_records(app.world_mut()));
    }
    if opts.capture.is_some() {
        capture(&mut app)?;
    } else if opts.headless {
        println!("Simulation tick {}", app.world().resource::<SimTick>().0);
    }
    Ok(())
}
