//! Ambition's rhythm game: a band's song on a [`bevy_note_highway`] track.
//!
//! The launcher lists "Rhythm", which opens the [`RHYTHM_ROUTE`] route. A
//! player chooses a song, it loads, and a menu offers to play it or to watch the band
//! (`docs/planning/engine/note-highway.md`, NH1 and NH2). A player presses a
//! lane's button as its note arrives; there is no strum. A pause stops the song
//! with a record scratch, and the end of the pause lets it go. The pause is the
//! game's own: on a route with no session, Escape does not open the shell's
//! menu. Where the shell's menu does open, it holds the song too.
//!
//! For a recording, `AMBITION_RHYTHM_START` is the second of the song to
//! start at, with the scripted band, and `AMBITION_RHYTHM_STEP` is the seconds each frame stands for,
//! without sound. `AMBITION_RHYTHM_SONG` is the cue of the song. `AMBITION_RHYTHM_STAR` is the second at which the quasar power
//! starts, with a full meter. `AMBITION_RHYTHM_LOOK` is `Prism` or `Classic`.

mod controls;
pub mod deck;
pub mod final_boss;
mod hud;
mod loading;
mod menu;
pub mod songs;
mod stage;
pub mod tavern;

use std::sync::Arc;

use ambition_platformer2d::asset_manager::platformer_assets::Platformer2dAssetCatalog;
use ambition_platformer2d::audio::selection::{FrontendAudioAppExt, FrontendAudioProfile};
use ambition_platformer2d::audio::{AudioOutputMode, MusicMix};
use ambition_platformer2d::game_shell::{
    ExperienceRegistration, ShellCommand, ShellExperienceRegistry, ShellPauseMenu, ShellRouteCatalog, ShellRouteSpec, ShellRouter,
};
use ambition_platformer2d::input::participant::{context_priority, ContextClaim, InputContextId};
use ambition_platformer2d::input::{DeclareGameControls as _, InputAction, InputParticipant, InputSet, MenuControlFrame, ParticipantContexts, VerbReader};
use ambition_platformer2d::platformer::camera_layers::{ACTIVITY_CAMERA_ORDER, ACTIVITY_UNDER_HUD_CAMERA_ORDER};
use ambition_platformer2d::render::ui_fonts::UiFonts;
use ambition_platformer2d::sfx::{ids, SfxEmitter, SfxMessage, SfxWriter};
use bevy::prelude::*;
use bevy_kira_audio::{AudioOutput, AudioSource};
use bevy_note_highway::core::{Performer, RunEvent};
use bevy_note_highway::{Highway, HighwayClock, HighwayEvent, HighwayHands, HighwayPerformer, HighwayStep, HighwaySystems, NoteHighwayPlugin};

use deck::{Deck, Tape, LEAD_IN};
use loading::SongLoad;
use menu::{Choices, Look, Row};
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

/// Everything of the open show. It goes when the show closes.
#[derive(Component)]
pub(crate) struct RhythmOwned;

pub(crate) enum Stage {
    /// The menu of the songs.
    Choosing,
    Loading(Box<SongLoad>),
    /// The menu before the song.
    Ready,
    Playing,
    Done,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Player {
    Hands,
    Script,
}

/// The show that is open on the route.
#[derive(Resource)]
pub(crate) struct Show {
    /// The route activation that opened it.
    activation: u64,
    song: usize,
    /// How many songs there are.
    songs: usize,
    stage: Stage,
    paused: bool,
    /// The chosen row of the open menu, a place in [`Show::rows`].
    row: usize,
    /// The next run to start: with a player, or with the scripted band.
    begin: Option<Player>,
    player: Player,
    /// The song's sound. `None` where there is no device.
    tape: Option<Arc<Tape>>,
    /// The last run is the best of its song and level.
    record: bool,
    /// What is left of a miss's shake, from 1 to 0.
    shake: f32,
    /// What is left of the quasar power's start, from 1 to 0.
    surge: f32,
    /// The quasar power, which comes and goes in a moment: 0 is off, 1 is on.
    power: f32,
}

/// Settings for a recording.
#[derive(Resource, Clone, Copy, Default)]
struct Recording {
    start: Option<f64>,
    step: Option<f32>,
    star: Option<f64>,
    look: Option<Look>,
}

impl Recording {
    fn from_env() -> Self {
        fn read<T: std::str::FromStr>(name: &str) -> Option<T> {
            std::env::var(name).ok()?.trim().parse().ok()
        }
        Self {
            start: read("AMBITION_RHYTHM_START"),
            step: read("AMBITION_RHYTHM_STEP"),
            star: read("AMBITION_RHYTHM_STAR"),
            look: std::env::var("AMBITION_RHYTHM_LOOK").ok().and_then(|name| ron::from_str(&name).ok()),
        }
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
        app.declare_game_controls(RHYTHM_EXPERIENCE, controls::controls());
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
        if !app.is_plugin_added::<NoteHighwayPlugin>() {
            app.add_plugins(NoteHighwayPlugin);
        }
        app
            .insert_resource(recording)
            .insert_resource(HighwayStep(recording.step))
            .insert_resource(Choices::load())
            .insert_resource(Songs::load().expect("the built-in songs are valid"));
        bevy_system_sleep::sleep_until(app, &[], the_show_is_on, |app| {
            app
                .add_systems(
                    Update,
                    (
                        (close_with_the_route, open_on_arrival, load_the_song).chain(),
                        // The hands are first: the press that closes a menu is not a note.
                        (play_the_notes, drive_the_menu, start_the_run, hold_the_record).chain().after(InputSet::Consume),
                        turn_the_record,
                    )
                        .chain()
                        .before(HighwaySystems::Play),
                )
                .add_systems(Update, claim_input.in_set(InputSet::ResolveContext))
                .add_systems(Update, hear_the_run.after(HighwaySystems::Play).run_if(resource_exists::<Show>))
                .add_systems(
                    Update,
                    (stage::follow_the_song, hud::show, hud::name_the_lanes.after(stage::follow_the_song)).after(hear_the_run).run_if(resource_exists::<Show>),
                );
        });
    }
}

fn the_show_is_on(world: &World) -> bool {
    activation(world.get_resource()).is_some() || world.contains_resource::<Show>()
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

fn load_of(songs: &Songs, song: usize) -> Stage {
    let (words, chart) = &songs.0[song];
    Stage::Loading(Box::new(SongLoad::new(words, chart.duration)))
}

#[allow(clippy::too_many_arguments)]
fn open_on_arrival(
    mut commands: Commands,
    recording: Res<Recording>,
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
    // A recording opens on its song.
    let named = std::env::var("AMBITION_RHYTHM_SONG").ok().and_then(|cue| songs.0.iter().position(|(song, _)| song.cue == cue));
    let song = named.unwrap_or(0);
    let stage = if named.is_some() || recording.start.is_some() { load_of(&songs, song) } else { Stage::Choosing };
    let camera = stage::build(&mut commands, server.as_deref(), catalog.as_deref(), meshes.as_deref_mut(), materials.as_deref_mut());
    hud::build(&mut commands, camera, fonts.as_deref());
    commands.insert_resource(Show { activation, song, songs: songs.0.len(), stage, paused: false, row: 0, begin: None, player: Player::Script, tape: None, record: false, shake: 0.0, surge: 0.0, power: 0.0 });
}

/// Load the song's layers, then open the menu. With no device to play on, the
/// menu opens at once and the song is silent.
fn load_the_song(
    show: Option<ResMut<Show>>,
    recording: Res<Recording>,
    mode: Option<Res<AudioOutputMode>>,
    server: Option<Res<AssetServer>>,
    catalog: Option<Res<Platformer2dAssetCatalog>>,
    sources: Option<ResMut<Assets<AudioSource>>>,
) {
    let Some(mut show) = show else { return };
    let show = &mut *show;
    let Stage::Loading(load) = &mut show.stage else { return };
    let sounds = recording.step.is_none() && mode.is_some_and(|mode| mode.emits_to_device());
    let (true, Some(server), Some(mut sources)) = (sounds, server, sources) else {
        show.stage = Stage::Ready;
        show.begin = recording.start.map(|_| Player::Script);
        return;
    };
    load.advance(&server, catalog.as_deref(), &mut sources);
    if !load.is_done() {
        return;
    }
    if let Stage::Loading(load) = std::mem::replace(&mut show.stage, Stage::Ready) {
        show.tape = Some(Arc::new(load.finish().0));
        show.begin = recording.start.map(|_| Player::Script);
    }
}

/// Put a new track on the stage, and start the song.
#[allow(clippy::too_many_arguments)]
fn start_the_run(
    mut commands: Commands,
    show: Option<ResMut<Show>>,
    songs: Res<Songs>,
    choices: Res<Choices>,
    recording: Res<Recording>,
    mix: Option<Res<MusicMix>>,
    old: Query<Entity, (With<Highway>, With<RhythmOwned>)>,
    device: Option<NonSendMut<AudioOutput>>,
) {
    let Some(mut show) = show else { return };
    let Some(player) = show.begin.take() else { return };
    for highway in &old {
        commands.entity(highway).try_despawn();
    }
    let (song, chart) = &songs.0[show.song];
    let from = recording.start.unwrap_or(0.0) - LEAD_IN;
    let volume = mix.map_or(1.0, |mix| mix.effective_music());
    let deck = show.tape.clone().zip(device).and_then(|(tape, mut device)| Deck::play(tape, from, volume, &mut device));
    info!("rhythm: {} starts, {player:?}, {}", song.cue, if deck.is_some() { "on the audio device" } else { "without sound" });
    if show.tape.is_some() && deck.is_none() {
        warn!("rhythm: the song could not start on the audio device; it plays without sound");
    }
    commands.insert_resource(deck.unwrap_or_else(|| Deck::silent(from)));
    let chart = match player {
        Player::Hands => Arc::new(chart.at_level(choices.level)),
        Player::Script => chart.clone(),
    };
    let mut highway = commands.spawn((RhythmOwned, Name::new("note highway"), Highway::starting_at(chart, from), HighwayClock(from), recording.look.unwrap_or(choices.look).highway(), stage::layer()));
    match player {
        Player::Hands => highway.insert(HighwayHands::default()),
        Player::Script => highway.insert(HighwayPerformer(Performer::with_mistakes(song.mistakes.iter().map(|&(from, to)| from..to)))),
    };
    show.player = player;
    show.stage = Stage::Playing;
    show.paused = false;
    (show.shake, show.surge) = (0.0, 0.0);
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

/// The pause button opens and closes the pause. In a menu, up and down choose a
/// row, left and right change its value, and select does it.
#[allow(clippy::too_many_arguments)]
fn drive_the_menu(
    mut commands: Commands,
    show: Option<ResMut<Show>>,
    mut choices: ResMut<Choices>,
    songs: Res<Songs>,
    shell_menu: Option<Res<ShellPauseMenu>>,
    verbs: VerbReader,
    menu: Option<Res<MenuControlFrame>>,
    highways: Query<Entity, (With<Highway>, With<RhythmOwned>)>,
    mut shell: MessageWriter<ShellCommand>,
    mut sfx: SfxWriter,
) {
    let Some(mut show) = show else { return };
    if shell_menu.is_some_and(|menu| menu.open) {
        return;
    }
    let press = menu.map_or_else(MenuControlFrame::default, |menu| *menu);
    // A pad's Start closes a menu too.
    let back = press.back || press.start;
    let rows = show.rows();
    let row = rows.get(show.row).copied();
    let sideways = i32::from(press.right) - i32::from(press.left);
    let chosen = if back {
        match show.stage {
            Stage::Playing if show.paused => Some(Row::Resume),
            Stage::Playing => None,
            Stage::Choosing => Some(Row::Leave),
            _ => Some(Row::Songs),
        }
    } else {
        row.filter(|_| press.select)
    };
    let sound = if rows.is_empty() && matches!(show.stage, Stage::Playing) && verbs.just_pressed(controls::PLAYER, InputAction::Start) {
        (show.paused, show.row) = (true, 0);
        ids::UI_MENU_ACCEPT
    } else if let Some(chosen) = chosen {
        match chosen {
            Row::Play => show.begin = Some(Player::Hands),
            Row::Watch => show.begin = Some(Player::Script),
            Row::Again => show.begin = Some(show.player),
            Row::Resume => show.paused = false,
            Row::Level | Row::Look | Row::Timing => {
                choices.step(chosen, 1);
                choices.save();
            }
            Row::Song(song) => {
                // One song's sound is about 90 MB: the old one goes first.
                show.tape = None;
                show.song = song;
                show.stage = load_of(&songs, song);
                show.row = 0;
            }
            Row::Change | Row::Songs => {
                for highway in &highways {
                    commands.entity(highway).try_despawn();
                }
                commands.remove_resource::<Deck>();
                (show.stage, show.row) = if chosen == Row::Songs { (Stage::Choosing, show.song) } else { (Stage::Ready, 0) };
                show.paused = false;
            }
            Row::Leave => {
                shell.write(ShellCommand::QuitToHome);
            }
        }
        if back { ids::UI_MENU_BACK } else { ids::UI_MENU_ACCEPT }
    } else if press.up != press.down && !rows.is_empty() {
        show.row = (show.row + if press.down { 1 } else { rows.len() - 1 }) % rows.len();
        ids::UI_MENU_MOVE
    } else if sideways != 0 && row.is_some_and(|row| choices.step(row, sideways)) {
        choices.save();
        ids::UI_MENU_MOVE
    } else {
        return;
    };
    sfx.write(SfxMessage::PlayWithGain { id: sound, emitter: SfxEmitter::Global, gain: 1.0 });
}

/// An open pause, the game's or the shell's, holds the record.
fn hold_the_record(show: Option<Res<Show>>, menu: Option<Res<ShellPauseMenu>>, deck: Option<ResMut<Deck>>) {
    let paused = show.is_some_and(|show| show.paused) || menu.is_some_and(|menu| menu.open);
    let going = !paused;
    if let Some(mut deck) = deck.filter(|deck| deck.is_going() != going) {
        deck.set_going(going);
    }
}

fn turn_the_record(
    time: Res<Time<Real>>,
    recording: Res<Recording>,
    choices: Res<Choices>,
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
        clock.0 = now - f64::from(choices.timing) / 1000.0;
    }
}

/// The player's hands on the track. For the scripted band, the fumble button.
fn play_the_notes(
    verbs: VerbReader,
    show: Option<ResMut<Show>>,
    deck: Option<Res<Deck>>,
    mut highways: Query<(&mut Highway, &HighwayClock, &mut HighwayPerformer, Option<&mut HighwayHands>), With<RhythmOwned>>,
) {
    let Some(mut show) = show else { return };
    let going = matches!(show.stage, Stage::Playing) && deck.is_some_and(|deck| deck.is_going());
    let (pressed, down) = controls::lanes(&verbs);
    for (mut highway, clock, mut performer, hands) in &mut highways {
        match hands {
            Some(mut hands) => {
                *hands = HighwayHands { pressed: if going { pressed } else { 0 }, down };
                if going && verbs.just_pressed(controls::PLAYER, controls::STAR) && highway.run.start_star() {
                    show.surge = 1.0;
                }
            }
            None if going && verbs.just_pressed(controls::PLAYER, controls::FUMBLE) => performer.0.fumble(clock.0, FUMBLE),
            None => {}
        }
    }
}

/// The player's part stops on a miss and returns on the next hit.
#[allow(clippy::too_many_arguments)]
fn hear_the_run(
    time: Res<Time>,
    step: Res<HighwayStep>,
    mut events: MessageReader<HighwayEvent>,
    mut show: ResMut<Show>,
    songs: Res<Songs>,
    mut choices: ResMut<Choices>,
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
            // A stray press spoils the streak, and not the song.
            RunEvent::Stray { .. } => show.shake = show.shake.max(0.5),
            RunEvent::Dropped { .. } => {
                if let Some(deck) = &deck {
                    deck.set_part(false);
                }
            }
            // A player chooses the moment.
            RunEvent::StarPhrase if show.player == Player::Hands => {}
            RunEvent::StarPhrase => {
                // The script uses the star meter as soon as it can.
                for (mut highway, _) in &mut highways {
                    if highway.run.start_star() {
                        show.surge = 1.0;
                    }
                }
            }
            RunEvent::Finished => {
                (show.stage, show.row) = (Stage::Done, 0);
                let score = highways.iter().next().map_or(0, |(highway, _)| highway.run.score());
                show.record = show.player == Player::Hands && choices.scored(&songs.0[show.song].0.cue, score);
                if show.record {
                    choices.save();
                }
            }
            RunEvent::HoldEnded { .. } | RunEvent::StarEnded => {}
        }
    }
}

#[cfg(test)]
mod tests;
