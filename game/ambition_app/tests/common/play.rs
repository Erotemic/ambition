//! A scripted play of a part of the game, to watch or to check.
//!
//! A play is a test that drives the shipped App by keys, as a person does. It
//! runs in two ways, from one script:
//!
//! - with no `AMBITION_FILM`, it draws nothing and is a check: it fails where
//!   the script cannot go on;
//! - with `AMBITION_FILM=DIR`, it is also filmed (`common::film`), with a
//!   caption file (`DIR/<name>.ass`) that says what the player does and names
//!   each cheat. `scripts/dev/film_play.sh` does this and makes the video.
//!
//! The steps read the live world and answer it (where a crystal is, where a
//! platform is), so a play survives a small change of its rooms.
//!
//! A play can cheat where the system under it has its own check, or where a
//! step is too hard to script. Each cheat is a method here whose name starts
//! with `cheat_`, and each one writes a caption: a viewer is never shown a
//! cheat as play.

use std::fmt::Write as _;
use std::path::PathBuf;

use ambition_platformer2d::characters::actor::{BodyHealth, CharacterForm, Invulnerability};
use ambition_platformer2d::engine_core as ae;
use ambition_platformer2d::platformer::markers::PrimaryPlayerOnly;
use ambition_platformer2d::world::collision::MovingPlatformSet;
use bevy::prelude::{App, Entity, UVec2, World};

use super::film;
use super::walk::{self, Hands, Keys, Press, Walker};
use super::world;

#[derive(Clone, Copy, PartialEq)]
enum Note {
    Chapter,
    Say,
    Cheat,
}

/// Where a blow comes from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum From {
    /// From its left: a blow sends it right.
    West,
    /// From its right.
    East,
    Below,
}

pub struct Play {
    pub app: App,
    name: String,
    dir: Option<PathBuf>,
    notes: Vec<(f64, Note, String)>,
    hands: Hands,
    /// The part to start at (`AMBITION_PLAY_FROM`), until the play is there.
    from: Option<String>,
    /// The last part to play (`AMBITION_PLAY_TO`).
    to: Option<String>,
    over: bool,
}

/// One part of a play, that a play can start at.
pub struct Part<'a> {
    pub name: &'a str,
    /// Where the player is when the part starts, for a play that starts here.
    pub room: &'a str,
    pub at: Option<ae::Vec2>,
    /// What the parts before it left in the save.
    pub flags: &'a [&'a str],
}

impl Play {
    /// A session of the shipped game with the player in `room`.
    pub fn open(name: &str, room: &str) -> Self {
        let named = |variable: &str| std::env::var(variable).ok().filter(|value| !value.is_empty());
        let dir = std::env::var_os("AMBITION_FILM").map(PathBuf::from);
        let app = match &dir {
            Some(dir) => {
                let size = std::env::var("AMBITION_FILM_SIZE").unwrap_or_else(|_| "960x540".into());
                let (w, h) = size.split_once('x').expect("AMBITION_FILM_SIZE is WIDTHxHEIGHT");
                let size = UVec2::new(w.parse().unwrap(), h.parse().unwrap());
                film::Shoot { dir: dir.clone(), name: name.into(), size, every: 2, rolling: false }
                    .app(None, crate::common::in_the_sandbox_hub)
            }
            None => {
                use ambition_app::app::{build_visible_app_with, VisibleRenderMode};
                let mut app = build_visible_app_with(VisibleRenderMode::NoWindow, true, crate::common::in_the_sandbox_hub);
                app.finish();
                app
            }
        };
        let mut app = crate::alices_reading_reaches_bob::the_player_enters(app, false);
        // A film takes long: an edit of a content file must not change it.
        app.world_mut().remove_resource::<ambition_content::content_watch::ContentSourceWatch>();
        app.world_mut().remove_resource::<ambition_content::content_watch::YarnSourceWatch>();
        let app = world::moved_to(app, room);
        Self { app, name: name.into(), dir, notes: Vec::new(), hands: Hands::default(), from: named("AMBITION_PLAY_FROM"), to: named("AMBITION_PLAY_TO"), over: false }
    }

    /// Play `part`, unless the play starts after it or ends before it. The
    /// film starts with the first part that is played.
    pub fn part(mut self, part: Part, play: impl FnOnce(&mut Self)) -> Self {
        if self.over || self.from.as_ref().is_some_and(|from| from != part.name) {
            return self;
        }
        if self.from.take().is_some() {
            {
                let mut save = self.app.world_mut().resource_mut::<ambition_platformer2d::persistence::save::AmbitionGameSave>();
                for flag in part.flags { save.data_mut().set_flag(*flag, true); }
            }
            self.app = world::moved_to(self.app, part.room);
            if let Some(at) = part.at { world::stand_primary_at(&mut self.app, at); }
            self.wait(20);
        }
        film::roll(&mut self.app);
        play(&mut self);
        self.over = self.to.as_deref() == Some(part.name);
        self
    }

    /// Wait until `done`, for `frames` at most. Answers whether it is.
    pub fn until(&mut self, frames: usize, done: impl Fn(&Self) -> bool) -> bool {
        for _ in 0..frames {
            if done(self) { return true; }
            self.wait(1);
        }
        done(self)
    }

    fn note(&mut self, kind: Note, text: &str) {
        let at = film::timecode(self.app.world()).unwrap_or(0.0);
        eprintln!("[play {at:7.1}s] {}{text}", match kind { Note::Chapter => "## ", Note::Say => "", Note::Cheat => "CHEAT: " });
        self.notes.push((at, kind, text.into()));
    }

    /// Name the part that starts now.
    pub fn chapter(&mut self, title: &str) {
        self.note(Note::Chapter, title);
    }

    /// Say what the player does now.
    pub fn say(&mut self, text: &str) {
        self.note(Note::Say, text);
    }

    /// The player takes no damage from now on. A play says this in the first
    /// part that it plays, whichever part that is.
    pub fn cheat_no_damage(&mut self) {
        self.note(Note::Cheat, "the player takes no damage");
        let world = self.app.world_mut();
        let mut q = world.query_filtered::<&mut BodyHealth, PrimaryPlayerOnly>();
        for mut health in q.iter_mut(world) {
            health.health.invulnerable.set(Invulnerability::SCRIPTED, true);
        }
    }

    /// Take `health` from `body` with no blow.
    pub fn cheat_wound(&mut self, body: Entity, to: i32, why: &str) {
        self.note(Note::Cheat, why);
        if let Some(mut health) = self.app.world_mut().get_mut::<BodyHealth>(body) {
            health.health.current = health.health.current.min(to);
        }
    }

    /// Put the player at `at` (its middle), at rest.
    pub fn cheat_place(&mut self, at: ae::Vec2, why: &str) {
        self.note(Note::Cheat, why);
        world::stand_primary_at(&mut self.app, at);
        self.wait(10);
    }

    pub fn step(&mut self, press: Press) {
        let mut keys = Keys::resume(&mut self.app, std::mem::take(&mut self.hands));
        keys.step(press);
        self.hands = keys.pause();
    }

    /// Hold one input for `frames`.
    pub fn hold(&mut self, press: Press, frames: usize) {
        for _ in 0..frames { self.step(press); }
    }

    pub fn wait(&mut self, frames: usize) {
        self.hold(Press::default(), frames);
    }

    /// Walk out of the room to `target`.
    pub fn go(&mut self, target: &str, zone: Option<&str>) {
        self.wait(1);
        world::go(&mut self.app, target, zone);
    }

    /// Walk to stand at `at`.
    pub fn go_to(&mut self, at: ae::Vec2, what: &str) {
        self.wait(1);
        world::go_to(&mut self.app, at, what);
    }

    /// Press Interact.
    pub fn interact(&mut self) {
        self.hold(Press { interact: true, ..Press::default() }, 2);
        self.wait(20);
    }

    pub fn player(&mut self) -> ae::BodyKinematics {
        let player = walk::the_player(self.app.world_mut());
        *self.app.world().get::<ae::BodyKinematics>(player).expect("the player has a body")
    }

    /// The middle of the player's feet.
    pub fn feet(&mut self) -> ae::Vec2 {
        let body = self.player();
        body.pos + ae::Vec2::new(0.0, body.size().y * 0.5)
    }

    pub fn on_ground(&mut self) -> bool {
        let player = walk::the_player(self.app.world_mut());
        self.app.world().get::<ae::BodyGroundState>(player).is_some_and(|ground| ground.on_ground)
    }

    /// The live bodies whose character id starts with `form`, and their places.
    pub fn bodies(&mut self, form: &str) -> Vec<(Entity, ae::Vec2)> {
        let world = self.app.world_mut();
        let mut q = world.query::<(Entity, &CharacterForm, &ae::BodyKinematics, &BodyHealth)>();
        q.iter(world)
            .filter(|(_, worn, _, health)| worn.id().starts_with(form) && health.alive())
            .map(|(entity, _, body, _)| (entity, body.pos))
            .collect()
    }

    pub fn at(&self, body: Entity) -> Option<ae::Vec2> {
        self.app.world().get::<ae::BodyKinematics>(body).map(|body| body.pos)
    }

    pub fn health(&self, body: Entity) -> Option<i32> {
        self.app.world().get::<BodyHealth>(body).filter(|health| health.alive()).map(|health| health.current())
    }

    /// The box of the moving platform `id`: its least corner, and its size.
    pub fn platform(&mut self, id: &str) -> (ae::Vec2, ae::Vec2) {
        let world = self.app.world_mut();
        let mut rooms = world.query::<&MovingPlatformSet>();
        rooms.iter(world)
            .find_map(|set| set.0.iter().find(|platform| platform.id == id).map(|platform| (platform.pos, platform.size)))
            .unwrap_or_else(|| panic!("the room has no platform `{id}`"))
    }

    /// Jump, and steer in the air to land with the feet at `x`. Answers
    /// whether the body is on the ground near it.
    pub fn leap(&mut self, x: f32) -> bool {
        self.leap_onto(|_| x)
    }

    /// [`Play::leap`] to a place that moves.
    pub fn leap_onto(&mut self, to: impl Fn(&mut Self) -> f32) -> bool {
        let mut keys_down = false;
        for frame in 0..150 {
            let x = to(self);
            let (feet, body, grounded) = (self.feet(), self.player(), self.on_ground());
            let off = x - feet.x;
            if grounded && frame > 12 {
                self.wait(1);
                return off.abs() < 60.0;
            }
            // Let go of the stick where the speed it has carries it there.
            let axis = if off.abs() < 6.0 || (off * body.vel.x > 0.0 && off.abs() < body.vel.x.abs() * 0.06) { 0.0 } else { off.signum() };
            self.step(Press { axis, jump_pressed: !keys_down, jump_held: frame < 26, ..Press::default() });
            keys_down = true;
        }
        false
    }

    /// Strike `body` one time from the side `from`, with the sword: stand
    /// there, face it, jump if it is over the blade, and swing. A swing that
    /// misses is tried again. Fails after `tries`.
    pub fn strike(&mut self, body: Entity, from: From, tries: usize) -> Result<(), String> {
        let gap = 46.0;
        let mut seen = Vec::new();
        for _ in 0..tries {
            let Some(at) = self.at(body) else { return Ok(()) };
            let before = self.health(body);
            // Too high for the level blade at the top of a jump: come in
            // close, and swing overhead.
            let high = from != From::Below && self.player().pos.y - at.y > 26.0 + 78.0;
            let gap = if high { 20.0 } else { gap };
            let x = at.x + match from { From::West => -gap, From::East => gap, From::Below => 0.0 };
            self.shuffle_to(x);
            let toward = match from { From::West => 1.0, From::East => -1.0, From::Below => 0.0 };
            if toward != 0.0 && self.player().facing * toward < 0.0 {
                self.hold(Press { axis: toward, ..Press::default() }, 3);
            }
            // How far over the middle of the body the target may be for the
            // swing: overhead, or level.
            let overhead = high || from == From::Below;
            let reach = if overhead { 62.0 } else { 26.0 };
            let mut swung = 0;
            for frame in 0..80 {
                let (Some(at), me, grounded) = (self.at(body), self.player(), self.on_ground()) else { return Ok(()) };
                let over = me.pos.y - at.y;
                let near = over <= reach && (overhead || over >= -reach);
                let mut press = Press { up: overhead, jump_held: !grounded, ..Press::default() };
                if near && swung == 0 {
                    press.attack = true;
                    swung = frame + 1;
                } else if swung == 0 && grounded && over > reach {
                    press.jump_pressed = true;
                    press.jump_held = true;
                }
                self.step(press);
                if self.health(body) != before { break; }
                if swung > 0 && frame > swung + 26 { break; }
            }
            let hit = self.health(body) != before;
            self.land();
            if hit {
                // The blow is over before the next one can be a new one.
                self.wait(24);
                return Ok(());
            }
            seen.push((at, self.player().pos));
        }
        Err(format!("{tries} swings from {from:?} did not land (target, player): {seen:?}"))
    }

    /// Wait for the ground.
    pub fn land(&mut self) {
        for _ in 0..120 {
            if self.on_ground() { return; }
            self.step(Press::default());
        }
    }

    /// Walk a short way on this surface to put the feet at `x`.
    pub fn shuffle_to(&mut self, x: f32) {
        self.land();
        for _ in 0..600 {
            let off = x - self.feet().x;
            if off.abs() <= 4.0 && self.player().vel.x.abs() < 20.0 { return; }
            // Creep over the last steps: the stop takes some distance.
            let axis = if off.abs() < 24.0 { 0.35 } else { 1.0 } * off.signum();
            self.step(Press { axis: if off.abs() <= 3.0 { 0.0 } else { axis }, ..Press::default() });
        }
    }

    /// Fight with the sword until `done`.
    pub fn fight(&mut self, foe: impl Fn(&World, Entity) -> bool, done: impl Fn(&World) -> bool, rally: ae::Vec2, seconds: usize) -> Result<usize, String> {
        self.wait(1);
        walk::fight(&mut Keys::new(&mut self.app), foe, done, rally, seconds * 60)
    }

    /// End the play: the last frames, and the captions.
    pub fn wrap(mut self) {
        assert!(self.from.is_none(), "the play has no part {:?}", self.from);
        let end = film::timecode(self.app.world()).unwrap_or(0.0);
        film::wrap(&mut self.app);
        if let Some(dir) = &self.dir {
            std::fs::write(dir.join(format!("{}.ass", self.name)), self.captions(end)).unwrap();
        }
    }

    fn captions(&self, end: f64) -> String {
        let clock = |t: f64| format!("{}:{:02}:{:05.2}", (t / 3600.0) as u32, (t / 60.0) as u32 % 60, t % 60.0);
        let mut out = String::from(
            "[Script Info]\nScriptType: v4.00+\nPlayResX: 960\nPlayResY: 540\n\n[V4+ Styles]\n\
             Format: Name, Fontname, Fontsize, PrimaryColour, OutlineColour, BackColour, Bold, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV\n\
             Style: Chapter,DejaVu Sans,24,&H00FFFFFF,&H00201020,&H90201020,1,3,6,0,8,20,20,16\n\
             Style: Say,DejaVu Sans,17,&H00FFFFFF,&H00201020,&H90201020,0,3,5,0,2,60,60,14\n\
             Style: Cheat,DejaVu Sans,17,&H0050D0FF,&H00201020,&H90201020,1,3,5,0,9,20,20,60\n\n\
             [Events]\nFormat: Layer, Start, End, Style, Text\n",
        );
        for (i, (at, kind, text)) in self.notes.iter().enumerate() {
            let (style, long) = match kind { Note::Chapter => ("Chapter", 3.5), Note::Say => ("Say", 6.0), Note::Cheat => ("Cheat", 5.0) };
            // A caption gives way to the next one of its kind.
            let next = self.notes[i + 1..].iter().find(|(_, other, _)| other == kind).map_or(end, |(next, ..)| *next);
            let stop = (at + long).min(next).min(end);
            let mark = if *kind == Note::Cheat { "CHEAT: " } else { "" };
            if stop > *at {
                writeln!(out, "Dialogue: 0,{},{},{style},{mark}{text}", clock(*at), clock(stop)).unwrap();
            }
        }
        out
    }
}
