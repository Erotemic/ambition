//! The show, played from the keyboard with no device and no renderer.

use super::*;
use bevy_note_highway::core::{Level, Run};

const FRAME: f32 = 1.0 / 60.0;

fn app() -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, NoteHighwayPlugin))
        .add_message::<ShellCommand>()
        .add_message::<ambition_platformer2d::sfx::OwnedSfxMessage>()
        .init_resource::<ButtonInput<KeyCode>>()
        .insert_resource(Recording { step: Some(FRAME), ..default() })
        .insert_resource(HighwayStep(Some(FRAME)))
        .insert_resource(Choices { level: Level::Easy, ..default() })
        .insert_resource(Songs::load().unwrap())
        .insert_resource(Show {
            activation: 1,
            song: 0,
            songs: 5,
            stage: Stage::Choosing,
            paused: false,
            row: 0,
            begin: None,
            player: Player::Script,
            on_pad: false,
            tape: None,
            record: false,
            shake: 0.0,
            surge: 0.0,
            power: 0.0,
        })
        .add_systems(
            Update,
            (
                (load_the_song, play_the_notes, drive_the_menu, start_the_run, hold_the_record, turn_the_record).chain().before(HighwaySystems::Play),
                hear_the_run.after(HighwaySystems::Play),
            ),
        );
    app
}

/// One frame, with `keys` down.
fn frame(app: &mut App, keys: &[KeyCode]) {
    let mut input = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
    input.clear();
    let old: Vec<_> = input.get_pressed().copied().filter(|key| !keys.contains(key)).collect();
    old.into_iter().for_each(|key| input.release(key));
    keys.iter().for_each(|key| input.press(*key));
    app.update();
}

fn track(app: &mut App) -> (f64, Run) {
    let (highway, clock) = app.world_mut().query::<(&Highway, &HighwayClock)>().single(app.world()).unwrap();
    (clock.0, highway.run.clone())
}

/// Play each note on its beat until `until`, and hold the held ones.
fn play_until(app: &mut App, until: f64) {
    const KEYS: [KeyCode; 5] = [KeyCode::KeyA, KeyCode::KeyS, KeyCode::KeyJ, KeyCode::KeyK, KeyCode::KeyL];
    loop {
        let (now, run) = track(app);
        if now >= until {
            return;
        }
        let next = now + f64::from(FRAME);
        let down: Vec<_> = run.chart().notes.iter().filter(|note| (note.time..note.end() + 0.05).contains(&next)).flat_map(|note| note.lanes()).map(|lane| KEYS[lane]).collect();
        frame(app, &down);
    }
}

#[test]
fn a_song_is_played_paused_and_played_on_from_the_keyboard() {
    let mut app = app();
    frame(&mut app, &[]);
    // The first song, and then Play.
    frame(&mut app, &[KeyCode::Enter]);
    frame(&mut app, &[]);
    assert!(matches!(app.world().resource::<Show>().stage, Stage::Ready));
    frame(&mut app, &[KeyCode::Enter]);
    play_until(&mut app, 12.0);
    let (_, run) = track(&mut app);
    assert!(run.hits() > 8 && run.misses() == 0 && run.streak() == run.hits(), "{} hits, {} misses, streak {}", run.hits(), run.misses(), run.streak());

    // One press of Escape pauses, and stays paused while it is held.
    for _ in 0..3 {
        frame(&mut app, &[KeyCode::Escape]);
    }
    assert!(app.world().resource::<Show>().paused);
    for _ in 0..90 {
        frame(&mut app, &[]);
    }
    let (stopped, _) = track(&mut app);
    frame(&mut app, &[]);
    assert_eq!(track(&mut app).0, stopped);

    // The engine's menu frame tells of the same key a frame late. It is not a
    // second press.
    app.insert_resource(ambition_platformer2d::input::MenuControlFrame { back: true, start: true, ..default() });
    frame(&mut app, &[]);
    assert!(app.world().resource::<Show>().paused);

    // The press that chooses "Play on" is not a note, and the song goes on.
    frame(&mut app, &[KeyCode::Space]);
    assert!(!app.world().resource::<Show>().paused);
    play_until(&mut app, 20.0);
    let (_, after) = track(&mut app);
    assert!(after.hits() > run.hits() && after.misses() == 0 && after.streak() == after.hits(), "{} hits, {} misses", after.hits(), after.misses());

    // Idle hands miss.
    while track(&mut app).0 < 26.0 {
        frame(&mut app, &[]);
    }
    assert!(track(&mut app).1.misses() > 3);
}

#[test]
fn each_song_is_chosen_from_the_menu_and_starts() {
    let mut app = app();
    let songs = app.world().resource::<Songs>().0.clone();
    assert_eq!(songs.len(), app.world().resource::<Show>().songs);
    for (place, (song, chart)) in songs.iter().enumerate() {
        frame(&mut app, &[]);
        // The menu opens on the last song.
        if place > 0 {
            frame(&mut app, &[KeyCode::ArrowDown]);
        }
        frame(&mut app, &[KeyCode::Enter]);
        frame(&mut app, &[]);
        frame(&mut app, &[KeyCode::Enter]);
        frame(&mut app, &[]);
        assert_eq!(app.world().resource::<Show>().song, place);
        assert_eq!(track(&mut app).1.chart().title, chart.title, "{}", song.cue);
        // Pause, and go up to "Choose a song", the row before the last.
        frame(&mut app, &[KeyCode::Escape]);
        for _ in 0..2 {
            frame(&mut app, &[]);
            frame(&mut app, &[KeyCode::ArrowUp]);
        }
        frame(&mut app, &[]);
        frame(&mut app, &[KeyCode::Enter]);
        assert!(matches!(app.world().resource::<Show>().stage, Stage::Choosing), "{}", song.cue);
    }
}
