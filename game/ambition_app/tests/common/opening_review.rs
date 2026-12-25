//! Film the opening (`common::film`). The native audio reader uses the length
//! of the clock file as the tick count.

use ambition_platformer2d::{
    cutscene::ActiveCutscene,
    dialog::DialogState,
    game_shell::ShellLauncherState,
};
use bevy::prelude::*;
use std::path::PathBuf;

pub fn directory() -> Option<PathBuf> {
    std::env::var_os("AMBITION_OPENING_REVIEW").map(PathBuf::from)
}

pub fn app(dir: PathBuf, room: Option<&str>, prepare: impl FnOnce(&mut App)) -> App {
    let name = if room.is_some() { "opening" } else { "reload" };
    super::film::Shoot { dir, name: name.into(), size: UVec2::new(768, 432), every: 3, rolling: true }.app(room, prepare)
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
