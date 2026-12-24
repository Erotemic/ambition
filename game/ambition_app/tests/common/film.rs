//! Film a played session: the game's own cameras, drawn off the screen, on a
//! 60 Hz simulation clock.
//!
//! A play is a test that steps the shipped App by keys (`common::walk::Keys`).
//! [`Shoot::app`] gives it an App that draws, and one frame of film is written
//! for each `every` ticks. A tick between two frames is simulated and not
//! drawn: on a software renderer the drawing is almost all of the cost.

use std::collections::VecDeque;
use std::fs::File;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};

use ambition_platformer2d::render::capture::{name_capture_quality_profile, CaptureTarget};
use bevy::camera::RenderTarget;
use bevy::prelude::*;
use bevy::render::gpu_readback::{Readback, ReadbackComplete};

/// What to film, and where to write it.
pub struct Shoot {
    /// The folder of the film. `<name>.mkv` must not be in it yet.
    pub dir: PathBuf,
    pub name: String,
    /// The width must be a multiple of 64: a row then has no GPU padding.
    pub size: UVec2,
    /// The simulation ticks from one frame of film to the next: 2 is 30 fps.
    pub every: u32,
    /// Film from the first tick. A play that loads first starts it with
    /// [`roll`] instead.
    pub rolling: bool,
}

#[derive(Resource)]
struct Film {
    encoder: Child,
    clock: File,
    finished: PathBuf,
    bytes: usize,
    every: u64,
    rolling: bool,
    tick: u64,
    written: u64,
    /// The frames asked for and not written, oldest first, each with its
    /// pixels once they come back.
    pending: VecDeque<(Entity, Option<Vec<u8>>)>,
}

impl Drop for Film {
    fn drop(&mut self) {
        let _ = File::create(&self.finished);
        drop(self.encoder.stdin.take());
        let status = self.encoder.wait();
        if !std::thread::panicking() {
            assert!(status.unwrap().success() && self.written > 0, "the film's encoder failed");
        }
    }
}

impl Shoot {
    /// The shipped App, drawn off the screen and filmed. `room` is the room a
    /// new session starts in.
    pub fn app(self, room: Option<&str>, prepare: impl FnOnce(&mut App)) -> App {
        assert_eq!(self.size.x % 64, 0, "a film's width is a multiple of 64");
        std::fs::create_dir_all(&self.dir).unwrap();
        let output = self.dir.join(format!("{}.mkv", self.name));
        assert!(!output.exists(), "{} is there: choose a new folder for the film", output.display());
        let clock = File::create(self.dir.join(format!("{}.ticks", self.name))).unwrap();
        eprintln!("[film] {} at {} quality", output.display(), name_capture_quality_profile());
        let encoder = Command::new("ffmpeg")
            .args(["-nostdin", "-loglevel", "error", "-f", "rawvideo", "-pixel_format", "rgba"])
            .args(["-video_size", &format!("{}x{}", self.size.x, self.size.y)])
            .args(["-framerate", &format!("60/{}", self.every), "-i", "-", "-an"])
            .args(["-c:v", "libx264", "-threads", "2", "-preset", "veryfast", "-crf", "17", "-pix_fmt", "yuv420p", "-g", "40"])
            .arg(output)
            .stdin(Stdio::piped())
            .spawn()
            .expect("ffmpeg for the film");
        let app = crate::shell_host_rendered::rendered_app_in_room_with(
            ambition_app::app::VisibleRenderMode::OffscreenGpu,
            room,
            prepare,
        );
        let mut app = crate::local_play_modes::gpu_capture(app, &format!("{}.png", self.name), self.size);
        app.insert_resource(Film {
            encoder,
            clock,
            finished: self.dir.join(format!("{}.finished", self.name)),
            bytes: (self.size.x * self.size.y * 4) as usize,
            every: self.every.into(),
            rolling: self.rolling,
            tick: 0,
            written: 0,
            pending: VecDeque::new(),
        });
        app.add_observer(develop);
        app.add_systems(First, open_the_eyes);
        app.add_systems(Last, expose);
        app.add_systems(PreUpdate, hide_diagnostics);
        app
    }
}

/// Start the film of an App that [`Shoot::app`] made; no effect in a play
/// that is not filmed.
pub fn roll(app: &mut App) {
    if let Some(mut film) = app.world_mut().get_resource_mut::<Film>() {
        film.rolling = true;
    }
}

/// The seconds of film so far.
pub fn timecode(world: &World) -> Option<f64> {
    world.get_resource::<Film>().map(|film| film.tick as f64 / 60.0)
}

/// Let the last frames come back from the renderer, so that the end of the
/// play is in the film.
pub fn wrap(app: &mut App) {
    let Some(mut film) = app.world_mut().get_resource_mut::<Film>() else { return };
    film.rolling = false;
    for _ in 0..600 {
        if app.world().resource::<Film>().pending.is_empty() {
            return;
        }
        app.update();
    }
    panic!("the last frames of the film did not come back");
}

/// A camera that this film turned off for a tick that is not drawn.
#[derive(Component)]
struct Shut;

/// A frame that the renderer reads this tick. A `Readback` answers on each
/// frame that it exists, so it is gone on the next one.
#[derive(Component)]
struct Exposure;

fn open_the_eyes(
    mut commands: Commands,
    mut cameras: Query<(Entity, &mut Camera), With<Shut>>,
    exposures: Query<Entity, With<Exposure>>,
) {
    for (entity, mut camera) in &mut cameras {
        camera.is_active = true;
        commands.entity(entity).remove::<Shut>();
    }
    for entity in &exposures {
        commands.entity(entity).despawn();
    }
}

/// The last of the tick: ask for a frame of film, or shut each camera that
/// draws on the film, so that the renderer has nothing to draw there. The
/// game's own systems see each camera as they left it. A camera that draws
/// somewhere else (a part-drawn body's picture) is not touched: its owner
/// can draw it one time and keep it.
fn expose(
    mut commands: Commands,
    target: Option<Res<CaptureTarget>>,
    mut film: ResMut<Film>,
    mut cameras: Query<(Entity, &mut Camera, &RenderTarget)>,
) {
    let Some(target) = target else { return };
    let due = film.rolling && film.tick % film.every == 0;
    if film.rolling {
        film.tick += 1;
        let ticks = film.tick;
        film.clock.set_len(ticks).unwrap();
    }
    if due {
        let asked = commands.spawn((Exposure, Readback::texture(target.image.clone()))).id();
        film.pending.push_back((asked, None));
        return;
    }
    for (entity, mut camera, to) in &mut cameras {
        if camera.is_active && matches!(to, RenderTarget::Image(image) if image.handle == target.image) {
            camera.is_active = false;
            commands.entity(entity).insert(Shut);
        }
    }
}

fn develop(event: On<ReadbackComplete>, mut film: ResMut<Film>) {
    let Some(place) = film.pending.iter().position(|(asked, _)| *asked == event.entity) else { return };
    assert_eq!(event.data.len(), film.bytes);
    film.pending[place].1 = Some(event.data.clone());
    while let Some((_, Some(_))) = film.pending.front() {
        let pixels = film.pending.pop_front().and_then(|(_, pixels)| pixels).unwrap();
        film.encoder.stdin.as_mut().unwrap().write_all(&pixels).unwrap();
        film.written += 1;
    }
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
