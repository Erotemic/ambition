//! The show, played from the keyboard with no audio device and no renderer.
//! The keys go through the shared controls, as in the game.

use super::*;
use ambition_platformer2d::input::{BindingTable, ButtonRoute, ContextualButtonHistory, InputProfile, MenuShortcutPages, PresetId, SeatBindings};
use leafwing_input_manager::plugin::{InputManagerPlugin, InputManagerSystem};
use leafwing_input_manager::prelude::{ActionState, InputMap};
use leafwing_input_manager::user_input::updating::CentralInputStore;
use bevy_note_highway::core::{Level, Run};

const FRAME: f32 = 1.0 / 60.0;

/// The menu frame of the one seat, as the host's router fills it.
fn route_the_menu(
    mut history: Local<ContextualButtonHistory>,
    store: Res<CentralInputStore>,
    seats: Query<(Entity, &ActionState<InputAction>, &BindingTable, &ParticipantContexts)>,
    mut frame: ResMut<MenuControlFrame>,
) {
    let (seat, actions, table, contexts) = seats.single().unwrap();
    history.sample(table, actions, &store, seat, None, ButtonRoute::from_contexts(Some(contexts)), false, true, MenuShortcutPages::default(), &mut frame);
}

fn app() -> App {
    let mut app = App::new();
    let (map, table): (InputMap<InputAction>, _) = ambition_input_opinions::recipe(PresetId::WasdJkl).with_controls(controls::controls()).resolve();
    let mut contexts = ParticipantContexts::default();
    contexts.declare(ContextClaim::capturing(RHYTHM_CONTEXT, 0));
    app.world_mut().spawn((InputParticipant { id: controls::PLAYER }, map, table, ActionState::<InputAction>::default(), contexts));
    app.add_plugins((MinimalPlugins, bevy::input::InputPlugin, InputManagerPlugin::<InputAction>::default(), NoteHighwayPlugin))
        .configure_sets(PreUpdate, InputManagerSystem::Tick.before(InputManagerSystem::Unify))
        .init_resource::<MenuControlFrame>()
        .add_systems(PreUpdate, route_the_menu.after(InputManagerSystem::Update))
        .add_message::<ShellCommand>()
        .add_message::<ambition_platformer2d::sfx::OwnedSfxMessage>()
        .insert_resource(Recording { step: Some(FRAME), ..default() })
        .insert_resource(HighwayStep(Some(FRAME)))
        .insert_resource(Choices { level: Level::Easy, ..default() })
        .insert_resource(Songs::load().unwrap())
        .insert_resource(Show {
            activation: 1,
            song: 0,
            songs: 11,
            stage: Stage::Choosing,
            paused: false,
            row: 0,
            begin: None,
            player: Player::Script,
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
    const KEYS: [KeyCode; 5] = [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4, KeyCode::Digit5];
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

/// Each keyboard preset names the lanes by the numbers, and a pad by its
/// own buttons. No key of the preset stays on a lane.
#[test]
fn the_lanes_are_named_for_the_device() {
    use ambition_platformer2d::input::{publish_seat_bindings, ActiveDevice, GamepadStyle};
    for preset in [PresetId::ArrowsZxc, PresetId::WasdJkl, PresetId::ArrowsQwer, PresetId::WasdUipo] {
        let mut app = App::new();
        let (map, table) = ambition_input_opinions::recipe(preset).with_controls(controls::controls()).resolve();
        app.init_resource::<SeatBindings>().add_systems(Update, publish_seat_bindings);
        app.world_mut().spawn((InputParticipant { id: controls::PLAYER }, map, table));
        app.update();
        let bindings = app.world().resource::<SeatBindings>().for_profile(controls::PLAYER.slot(), InputProfile::Gameplay);
        let names = |device| controls::LANES.map(|lane| bindings.label_for(&lane, device).unwrap());
        assert_eq!(names(ActiveDevice::Keyboard), ["1", "2", "3", "4", "5"], "{preset:?}");
        assert_eq!(names(ActiveDevice::Gamepad(GamepadStyle::PlayStation))[4], "Cross", "{preset:?}");
        assert_eq!(bindings.label_for(&controls::STAR, ActiveDevice::Keyboard).unwrap(), "Space");
    }
}
