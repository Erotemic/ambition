//! Record the opening with the game camera and a 60 Hz simulation clock.
//! The native audio reader uses the length of the clock file as the tick count.

use ambition_platformer2d::{
    cutscene::ActiveCutscene,
    dialog::DialogState,
    game_shell::ShellLauncherState,
    render::capture::{CaptureTarget, name_capture_quality_profile},
};
use bevy::{
    prelude::*,
    render::gpu_readback::{Readback, ReadbackComplete},
};
use std::{
    fs::File,
    io::Write,
    path::PathBuf,
    process::{Child, Command, Stdio},
};

#[derive(Resource)]
struct Film {
    encoder: Child,
    clock: File,
    finished: PathBuf,
    tick: u64,
    frames: u64,
}

impl Drop for Film {
    fn drop(&mut self) {
        let _ = File::create(&self.finished);
        drop(self.encoder.stdin.take());
        let status = self.encoder.wait();
        if !std::thread::panicking() {
            assert!(
                status.unwrap().success() && self.frames > 0,
                "the opening encoder failed"
            );
        }
    }
}

fn frame(event: On<ReadbackComplete>, mut film: ResMut<Film>) {
    // Each row has 768 RGBA pixels. No GPU padding is necessary.
    assert_eq!(event.data.len(), 768 * 432 * 4);
    if film.frames * 3 < film.tick {
        film.encoder
            .stdin
            .as_mut()
            .unwrap()
            .write_all(&event.data)
            .unwrap();
        film.frames += 1;
    }
}

fn record(mut commands: Commands, target: Res<CaptureTarget>, mut film: ResMut<Film>) {
    if film.tick == 0 {
        commands
            .spawn(Readback::texture(target.image.clone()))
            .observe(frame);
    }
    film.tick += 1;
    film.clock.set_len(film.tick).unwrap();
}

pub(super) fn timecode(world: &World) -> Option<f64> {
    world.get_resource::<Film>().map(|film| film.tick as f64 / 60.0)
}

pub fn directory() -> Option<PathBuf> {
    std::env::var_os("AMBITION_OPENING_REVIEW").map(PathBuf::from)
}

pub fn app(dir: PathBuf, room: Option<&str>, prepare: impl FnOnce(&mut App)) -> App {
    let name = if room.is_some() { "opening" } else { "reload" };
    std::fs::create_dir_all(&dir).unwrap();
    let output = dir.join(format!("{name}.mkv"));
    assert!(!output.exists(), "choose a new opening review directory");
    let clock = File::create(dir.join(format!("{name}.ticks"))).unwrap();
    eprintln!(
        "Opening review at {} quality",
        name_capture_quality_profile()
    );
    let encoder = Command::new("ffmpeg")
        .args([
            "-nostdin",
            "-loglevel",
            "error",
            "-f",
            "rawvideo",
            "-pixel_format",
            "rgba",
            "-video_size",
            "768x432",
            "-framerate",
            "20",
            "-i",
            "-",
            "-an",
            "-c:v",
            "libx264",
            "-threads",
            "2",
            "-preset",
            "veryfast",
            "-crf",
            "17",
            "-pix_fmt",
            "yuv420p",
            "-g",
            "40",
        ])
        .arg(output)
        .stdin(Stdio::piped())
        .spawn()
        .expect("ffmpeg for the opening review");
    let app = crate::shell_host_rendered::rendered_app_in_room_with(
        ambition_app::app::VisibleRenderMode::OffscreenGpu,
        room,
        prepare,
    );
    let mut app = crate::local_play_modes::gpu_capture(app, "opening.png", UVec2::new(768, 432));
    app.insert_resource(Film {
        encoder,
        clock,
        finished: dir.join(format!("{name}.finished")),
        tick: 0,
        frames: 0,
    });
    app.add_systems(Last, record);
    app.add_systems(PreUpdate, hide_diagnostics);
    app
}

fn hide_diagnostics(
    mut settings: ResMut<ambition_platformer2d::persistence::settings::UserSettings>,
    mut developer: Option<ResMut<ambition_platformer2d::dev_tools::dev_tools::DeveloperTools>>,
) {
    if settings.video.show_fps {
        settings.video.show_fps = false;
    }
    if settings.gameplay.debug_hud_visible {
        settings.gameplay.debug_hud_visible = false;
    }
    if let Some(dev) = developer.as_mut().filter(|dev| dev.show_hud) {
        dev.show_hud = false;
    }
}

pub fn watch_startup(app: &mut App) {
    ambition_app::app::shell_host::compose_ambition_startup_sequence(app);
    for _ in 0..60 * 90 {
        app.update();
        if app
            .world()
            .get_resource::<ShellLauncherState>()
            .is_some_and(|launcher| launcher.active)
        {
            for _ in 0..60 {
                app.update();
            }
            return;
        }
    }
    panic!("the vanity sequence did not reach the launcher");
}

#[derive(Resource, Default)]
pub struct Reader(String);

/// Before a confirm, let the line appear. Read at about four words per second.
/// A second confirm on the same text can advance it without a second pause.
pub fn read(app: &mut App) {
    if !app.world().contains_resource::<Reader>() {
        return;
    }
    let mut previous = String::new();
    for elapsed in 0..60 * 30 {
        let world = app.world();
        let mut line = world
            .get_resource::<DialogState>()
            .filter(|d| d.active())
            .map(|d| {
                let mut text = d.body();
                for option in d.options() {
                    text.push(' ');
                    text.push_str(&option.label);
                }
                text
            })
            .unwrap_or_default();
        if line.is_empty() {
            if let Some((_, text)) = world
                .resource::<ActiveCutscene>()
                .iter()
                .find_map(|s| s.presentation.dialogue.as_ref())
            {
                line = text.clone();
            }
        }
        if line.is_empty()
            && elapsed < 30
            && world
                .get_resource::<DialogState>()
                .is_some_and(|d| d.active())
        {
            app.update();
            continue;
        }
        if line.is_empty() || world.resource::<Reader>().0 == line {
            break;
        }
        // The menu can follow the line while the speaker's text stays visible.
        let unread = line
            .strip_prefix(world.resource::<Reader>().0.as_str())
            .unwrap_or(&line);
        if previous == line && elapsed >= 40 + 15 * unread.split_whitespace().count() {
            app.world_mut().resource_mut::<Reader>().0 = line;
            break;
        }
        previous = line;
        app.update();
    }
}
