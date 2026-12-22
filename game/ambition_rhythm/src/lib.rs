//! Ambition's rhythm game: a band's song on a [`bevy_note_highway`] track.
//!
//! The launcher lists "Rhythm", which opens the [`RHYTHM_ROUTE`] route. The
//! song loads, and a scripted performer plays it
//! (`docs/planning/engine/note-highway.md`, NH1). The M key or the west
//! button of a pad makes the performer fumble. A pause stops the song with a
//! record scratch, and the end of the pause lets it go. Back (Escape) opens the
//! game's own pause: on a route with no session, Escape does not open the
//! shell's menu. Where the shell's menu does open, it holds the song too.
//!
//! For a recording, `AMBITION_RHYTHM_START` is the second of the song to
//! start at, and `AMBITION_RHYTHM_STEP` is the seconds each frame stands for,
//! without sound. `AMBITION_RHYTHM_STAR` is the second at which the star power
//! starts, with a full meter.

pub mod deck;
mod hud;
mod loading;
pub mod songs;
mod stage;

use std::sync::Arc;

use ambition_platformer2d::asset_manager::platformer_assets::Platformer2dAssetCatalog;
use ambition_platformer2d::audio::selection::{FrontendAudioAppExt, FrontendAudioProfile};
use ambition_platformer2d::audio::{AudioOutputMode, MusicMix};
use ambition_platformer2d::game_shell::{
    ExperienceRegistration, ShellCommand, ShellExperienceRegistry, ShellPauseMenu, ShellRouteCatalog, ShellRouteSpec, ShellRouter,
};
use ambition_platformer2d::input::participant::{context_priority, ContextClaim, InputContextId};
use ambition_platformer2d::input::{InputParticipant, InputSet, MenuControlFrame, ParticipantContexts};
use ambition_platformer2d::platformer::camera_layers::{ACTIVITY_CAMERA_ORDER, ACTIVITY_UNDER_HUD_CAMERA_ORDER};
use ambition_platformer2d::render::ui_fonts::UiFonts;
use ambition_platformer2d::sfx::{ids, SfxEmitter, SfxMessage, SfxWriter};
use bevy::prelude::*;
use bevy_kira_audio::{AudioOutput, AudioSource};
use bevy_note_highway::core::{Performer, RunEvent};
use bevy_note_highway::{Highway, HighwayClock, HighwayEvent, HighwayPerformer, HighwayStep, HighwaySystems, NoteHighwayPlugin};

use deck::{Deck, LEAD_IN};
use loading::SongLoad;
use songs::Songs;

/// The launcher route of the game.
pub const RHYTHM_ROUTE: &str = "rhythm";
/// The experience that owns it.
pub const RHYTHM_EXPERIENCE: &str = "ambition_rhythm";
/// The show has the input of the players while it is open. A surface with no
/// claim gets no menu input.
pub const RHYTHM_CONTEXT: InputContextId = InputContextId("rhythm");
/// The provider whose library has the songs and the menu sounds.
const AUDIO_PROVIDER: &str = "ambition";
/// Seconds of the song that a fumble spoils.
const FUMBLE: f64 = 0.9;

/// The rows of the pause: go on, and go home.
pub(crate) const PAUSE_ROWS: [&str; 2] = ["Play on", "Leave the stage"];

/// Everything of the open show. It goes when the show closes.
#[derive(Component)]
pub(crate) struct RhythmOwned;

pub(crate) enum Stage {
    Loading(Box<SongLoad>),
    Playing,
    Done,
}

/// The show that is open on the route.
#[derive(Resource)]
pub(crate) struct Show {
    /// The route activation that opened it.
    activation: u64,
    song: usize,
    stage: Stage,
    /// The chosen row of the open pause, a place in [`PAUSE_ROWS`].
    pause: Option<usize>,
    /// What is left of a miss's shake, from 1 to 0.
    shake: f32,
    /// What is left of the star power's start, from 1 to 0.
    surge: f32,
    /// The star power, which comes and goes in a moment: 0 is off, 1 is on.
    power: f32,
}

/// Settings for a recording.
#[derive(Resource, Clone, Copy, Default)]
struct Recording {
    start: Option<f64>,
    step: Option<f32>,
    star: Option<f64>,
}

impl Recording {
    fn from_env() -> Self {
        fn read<T: std::str::FromStr>(name: &str) -> Option<T> {
            std::env::var(name).ok()?.trim().parse().ok()
        }
        Self { start: read("AMBITION_RHYTHM_START"), step: read("AMBITION_RHYTHM_STEP"), star: read("AMBITION_RHYTHM_STAR") }
    }
}

pub struct AmbitionRhythmPlugin;

impl Plugin for AmbitionRhythmPlugin {
    fn build(&self, app: &mut App) {
        app.world_mut()
            .get_resource_or_insert_with(ShellRouteCatalog::default)
            .register(ShellRouteSpec::new(RHYTHM_ROUTE, RHYTHM_EXPERIENCE));
        app.world_mut().get_resource_or_insert_with(ShellExperienceRegistry::default).register(
            ExperienceRegistration::new(RHYTHM_EXPERIENCE, "Rhythm", RHYTHM_ROUTE)
                .with_description("The band plays its songs on a note highway")
                .with_launcher_look("boss_stage"),
        );
        // The deck plays the song, so the route has no music of its own.
        app.declare_route_frontend_audio(
            RHYTHM_ROUTE,
            FrontendAudioProfile::new(AUDIO_PROVIDER).with_sfx([
                ids::UI_MENU_MOVE,
                ids::UI_MENU_ACCEPT,
                ids::UI_MENU_BACK,
            ]),
        );
        let recording = Recording::from_env();
        app.add_plugins(NoteHighwayPlugin)
            .insert_resource(recording)
            .insert_resource(HighwayStep(recording.step))
            .insert_resource(Songs::load().expect("the built-in songs are valid"))
            .add_systems(
                Update,
                (
                    (close_with_the_route, open_on_arrival, load_the_song).chain(),
                    (drive_the_pause, hold_the_record, fumble).chain().after(InputSet::Consume),
                    turn_the_record,
                )
                    .chain()
                    .before(HighwaySystems::Play),
            )
            .add_systems(Update, claim_input.in_set(InputSet::ResolveContext))
            .add_systems(Update, hear_the_run.after(HighwaySystems::Play).run_if(resource_exists::<Show>))
            .add_systems(
                Update,
                (stage::follow_the_song, hud::show).after(hear_the_run).run_if(resource_exists::<Show>),
            );
    }
}

fn activation(router: Option<&ShellRouter>) -> Option<u64> {
    router?.active.as_ref().filter(|active| active.route_id.as_str() == RHYTHM_ROUTE).map(|active| active.activation_id.0)
}

/// The show ends with its route activation, and nothing of it stays.
fn close_with_the_route(mut commands: Commands, router: Option<Res<ShellRouter>>, show: Option<Res<Show>>, owned: Query<Entity, With<RhythmOwned>>) {
    let Some(show) = show else { return };
    if activation(router.as_deref()) == Some(show.activation) {
        return;
    }
    commands.remove_resource::<Show>();
    commands.remove_resource::<Deck>();
    for entity in &owned {
        commands.entity(entity).try_despawn();
    }
}

#[allow(clippy::too_many_arguments)]
fn open_on_arrival(
    mut commands: Commands,
    router: Option<Res<ShellRouter>>,
    show: Option<Res<Show>>,
    songs: Res<Songs>,
    server: Option<Res<AssetServer>>,
    catalog: Option<Res<Platformer2dAssetCatalog>>,
    mut meshes: Option<ResMut<Assets<Mesh>>>,
    mut materials: Option<ResMut<Assets<StandardMaterial>>>,
    fonts: Option<Res<UiFonts>>,
) {
    let (Some(activation), None) = (activation(router.as_deref()), show) else { return };
    let song = 0;
    let (words, chart) = &songs.0[song];
    let camera = stage::build(&mut commands, server.as_deref(), catalog.as_deref(), meshes.as_deref_mut(), materials.as_deref_mut());
    hud::build(&mut commands, camera, words, &chart.title, fonts.as_deref());
    commands.insert_resource(Show { activation, song, stage: Stage::Loading(Box::new(SongLoad::new(words, chart.duration))), pause: None, shake: 0.0, surge: 0.0, power: 0.0 });
}

/// Load the song's layers, then start it. With no device to play on, the
/// song starts at once and is silent.
#[allow(clippy::too_many_arguments)]
fn load_the_song(
    mut commands: Commands,
    show: Option<ResMut<Show>>,
    songs: Res<Songs>,
    recording: Res<Recording>,
    mode: Option<Res<AudioOutputMode>>,
    mix: Option<Res<MusicMix>>,
    server: Option<Res<AssetServer>>,
    catalog: Option<Res<Platformer2dAssetCatalog>>,
    sources: Option<ResMut<Assets<AudioSource>>>,
    device: Option<NonSendMut<AudioOutput>>,
) {
    let Some(mut show) = show else { return };
    let show = &mut *show;
    let Stage::Loading(load) = &mut show.stage else { return };
    let sounds = recording.step.is_none() && mode.is_some_and(|mode| mode.emits_to_device());
    if let (true, Some(server), Some(mut sources)) = (sounds, server, sources) {
        load.advance(&server, catalog.as_deref(), &mut sources);
        if !load.is_done() {
            return;
        }
    }
    let Stage::Loading(load) = std::mem::replace(&mut show.stage, Stage::Playing) else { return };
    let (song, chart) = &songs.0[show.song];
    let from = recording.start.unwrap_or(0.0) - LEAD_IN;
    let volume = mix.map_or(1.0, |mix| mix.effective_music());
    let deck = device.filter(|_| sounds).and_then(|mut device| {
        let (tape, _) = load.finish();
        Deck::play(Arc::new(tape), from, volume, &mut device)
    });
    info!("rhythm: {} starts, {}", song.cue, if deck.is_some() { "on the audio device" } else { "without sound" });
    if sounds && deck.is_none() {
        warn!("rhythm: the song could not start on the audio device; it plays without sound");
    }
    commands.insert_resource(deck.unwrap_or_else(|| Deck::silent(from)));
    let performer = Performer::with_mistakes(song.mistakes.iter().map(|&(from, to)| from..to));
    commands.spawn((
        RhythmOwned,
        Name::new("note highway"),
        Highway::starting_at(chart.clone(), from),
        HighwayClock(from),
        HighwayPerformer(performer),
        stage::layer(),
    ));
}

/// While the show has the input, it draws over the HUD and the on-screen pad.
/// A menu above it is on the HUD camera, so then the show draws under that.
fn claim_input(
    show: Option<Res<Show>>,
    menu: Option<Res<ShellPauseMenu>>,
    mut participants: Query<&mut ParticipantContexts, With<InputParticipant>>,
    mut cameras: Query<&mut Camera, With<stage::StageCamera>>,
) {
    let open = show.is_some();
    let order = if menu.is_some_and(|menu| menu.open) { ACTIVITY_UNDER_HUD_CAMERA_ORDER } else { ACTIVITY_CAMERA_ORDER };
    for mut camera in &mut cameras {
        if camera.order != order {
            camera.order = order;
        }
    }
    for mut contexts in &mut participants {
        // Touch the component only when the claim moves.
        if contexts.is_declared(RHYTHM_CONTEXT) != open {
            contexts.sync(ContextClaim::capturing(RHYTHM_CONTEXT, context_priority::DIALOGUE - 10), open);
        }
    }
}

/// Back opens and closes the pause; its rows play on or go home. After the
/// song, select and back go home.
fn drive_the_pause(
    show: Option<ResMut<Show>>,
    shell_menu: Option<Res<ShellPauseMenu>>,
    input: Option<Res<MenuControlFrame>>,
    mut shell: MessageWriter<ShellCommand>,
    mut sfx: SfxWriter,
) {
    let (Some(mut show), Some(input)) = (show, input) else { return };
    if shell_menu.is_some_and(|menu| menu.open) {
        return;
    }
    let sound = match (&show.stage, show.pause) {
        (Stage::Loading(_), _) if input.back => {
            shell.write(ShellCommand::QuitToHome);
            ids::UI_MENU_BACK
        }
        (Stage::Done, _) if input.select || input.back => {
            shell.write(ShellCommand::QuitToHome);
            ids::UI_MENU_ACCEPT
        }
        (Stage::Playing, None) if input.back => {
            show.pause = Some(0);
            ids::UI_MENU_ACCEPT
        }
        (Stage::Playing, Some(_)) if input.back => {
            show.pause = None;
            ids::UI_MENU_BACK
        }
        (Stage::Playing, Some(row)) if input.up != input.down => {
            show.pause = Some((row + 1) % PAUSE_ROWS.len());
            ids::UI_MENU_MOVE
        }
        (Stage::Playing, Some(row)) if input.select => {
            if row == 0 {
                show.pause = None;
            } else {
                shell.write(ShellCommand::QuitToHome);
            }
            ids::UI_MENU_ACCEPT
        }
        _ => return,
    };
    sfx.write(SfxMessage::PlayWithGain { id: sound, emitter: SfxEmitter::Global, gain: 1.0 });
}

/// An open pause, the game's or the shell's, holds the record.
fn hold_the_record(show: Option<Res<Show>>, menu: Option<Res<ShellPauseMenu>>, deck: Option<ResMut<Deck>>) {
    let paused = show.is_some_and(|show| show.pause.is_some()) || menu.is_some_and(|menu| menu.open);
    let going = !paused;
    if let Some(mut deck) = deck.filter(|deck| deck.is_going() != going) {
        deck.set_going(going);
    }
}

fn turn_the_record(
    time: Res<Time<Real>>,
    recording: Res<Recording>,
    mix: Option<Res<MusicMix>>,
    deck: Option<ResMut<Deck>>,
    mut clocks: Query<&mut HighwayClock, With<RhythmOwned>>,
) {
    let Some(mut deck) = deck else { return };
    if let Some(mix) = mix.filter(|mix| mix.is_changed()) {
        deck.set_volume(mix.effective_music());
    }
    let now = deck.advance(recording.step.map_or_else(|| time.delta_secs_f64(), f64::from));
    for mut clock in &mut clocks {
        clock.0 = now;
    }
}

/// Make the performer miss, as a blow to the final boss will.
fn fumble(
    keys: Option<Res<ButtonInput<KeyCode>>>,
    pads: Query<&Gamepad>,
    deck: Option<Res<Deck>>,
    mut performers: Query<(&HighwayClock, &mut HighwayPerformer), With<RhythmOwned>>,
) {
    let pressed = keys.is_some_and(|keys| keys.just_pressed(KeyCode::KeyM)) || pads.iter().any(|pad| pad.just_pressed(GamepadButton::West));
    if !pressed || !deck.is_some_and(|deck| deck.is_going()) {
        return;
    }
    for (clock, mut performer) in &mut performers {
        performer.0.fumble(clock.0, FUMBLE);
    }
}

/// The player's part stops on a miss and returns on the next hit.
fn hear_the_run(
    time: Res<Time>,
    step: Res<HighwayStep>,
    mut events: MessageReader<HighwayEvent>,
    mut show: ResMut<Show>,
    deck: Option<Res<Deck>>,
    mut recording: ResMut<Recording>,
    mut highways: Query<(&mut Highway, &HighwayClock), With<RhythmOwned>>,
) {
    let seconds = step.0.unwrap_or_else(|| time.delta_secs());
    show.shake = (show.shake - seconds * 3.5).max(0.0);
    show.surge = (show.surge - seconds * 0.6).max(0.0);
    let on = highways.iter().any(|(highway, _)| highway.run.star_active());
    show.power += (f32::from(u8::from(on)) - show.power) * (1.0 - (-4.0 * seconds).exp());
    for (mut highway, clock) in &mut highways {
        if recording.star.is_some_and(|star| clock.0 >= star) {
            recording.star = None;
            highway.run.add_star(1.0);
            highway.run.start_star();
            show.surge = 1.0;
        }
    }
    for HighwayEvent { event, .. } in events.read() {
        match event {
            RunEvent::Hit { .. } => {
                if let Some(deck) = &deck {
                    deck.set_part(true);
                }
            }
            RunEvent::Missed { .. } => {
                show.shake = 1.0;
                if let Some(deck) = &deck {
                    deck.set_part(false);
                }
            }
            RunEvent::StarPhrase => {
                // The script uses the star meter as soon as it can.
                for (mut highway, _) in &mut highways {
                    if highway.run.start_star() {
                        show.surge = 1.0;
                    }
                }
            }
            RunEvent::Finished => show.stage = Stage::Done,
            RunEvent::HoldEnded { .. } | RunEvent::StarEnded => {}
        }
    }
}
