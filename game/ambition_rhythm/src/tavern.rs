//! A band's song on a stage in the world, as the players of this machine see
//! and hear it.
//!
//! The simulation plays the song and judges each note
//! (`ambition_tables::band`). For each player of this machine who sits in,
//! this module draws the track of that player's instrument over the lower
//! part of that player's view, and sends the lanes that the player holds as
//! input of its seat. The world goes on behind the track.
//!
//! The song's sound is one [`Deck`] that follows the simulation's clock. Each
//! instrument is a track of its own on the tape. An instrument that players
//! have sounds while one of them hits its notes. A miss sounds too, also when
//! another player hits that note.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use ambition_platformer2d::lives::performance::PlayingItem;
use ambition_platformer2d::lives::seating::FurnitureUse;
use ambition_platformer2d::asset_manager::platformer_assets::Platformer2dAssetCatalog;
use ambition_platformer2d::audio::music::LiveRoomMusic;
use ambition_platformer2d::audio::{AudioOutputMode, MusicMix};
use ambition_platformer2d::characters::control::{DrivingParticipant, PlayerSlot, SeatActivityPresses};
use ambition_platformer2d::engine_core::ActivityPress;
use ambition_platformer2d::input::participant::SeatInputContexts;
use ambition_platformer2d::input::{ActiveDevice, InputOwner, ParticipantId, PhysicalControl, SeatActiveDevices, SeatDeviceOwners};
use ambition_platformer2d::platformer::camera_layers::{ACTIVITY_CAMERA_ORDER, ACTIVITY_RENDER_LAYER, ACTIVITY_VIEWS};
use ambition_platformer2d::platformer::lifecycle::{LiveRooms, LiveSessionScope, SpawnSessionScopedExt as _};
use ambition_platformer2d::render::ui_fonts::{UiFontWeight, UiFonts};
use ambition_platformer2d::render::ui_surface::ParticipantSurface;
use ambition_platformer2d::sfx::{SfxEmitter, SfxId, SfxMessage, SfxWriter};
use ambition_tables::band::{Ask, BandPlayer, BandSong, BandSongs, Bands};
use ambition_tables::claim::{local_slots, seat_of, AtActivity, ACTIVITY_CONTEXT};
use bevy::camera::visibility::RenderLayers;
use bevy::camera::{ClearColorConfig, Viewport};
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::prelude::*;
use bevy_kira_audio::{AudioOutput, AudioSource};
use bevy_note_highway::core::RunEvent;
use bevy_note_highway::{Highway, HighwayClock, HighwayEvent, HighwayFollows, HighwaySystems, NoteHighwayPlugin};

use crate::deck::{follow, Deck, Tape};
use crate::loading::SongLoad;
use crate::menu::Choices;

/// The part of the view, from its lower edge, that the track covers.
const SHARE: f32 = 0.62;
const FIELD_OF_VIEW: f32 = 50.0;
/// The score is under the player's health and purse.
const BELOW_THE_VITALS: f32 = 114.0;
/// The strip under the track, for the names of the lanes.
const STRIP: f32 = 50.0;
/// From lane to lane on the near edge of the track, as a share of the track's
/// height on the screen.
const LANE_STEP: f32 = 0.16;
/// The sound may leave the simulation's clock by this many seconds before it
/// starts again at the right place.
const DRIFT: f64 = 0.09;
const MISS_CUE: &str = "show.missed_note";

const INK: Color = Color::srgb(0.97, 0.94, 0.86);
const PLATE: Color = Color::srgba(0.07, 0.05, 0.09, 0.78);

/// The keys and the pad buttons of the lanes, from the left: those of the
/// rhythm game.
const KEYS: [KeyCode; 5] = [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4, KeyCode::Digit5];
const PADS: [GamepadButton; 5] =
    [GamepadButton::LeftTrigger2, GamepadButton::LeftTrigger, GamepadButton::RightTrigger, GamepadButton::RightTrigger2, GamepadButton::South];
const STAR: (KeyCode, GamepadButton) = (KeyCode::Space, GamepadButton::North);
const LEAVE: (KeyCode, GamepadButton) = (KeyCode::KeyL, GamepadButton::Select);

/// The track that a player of this machine sees.
#[derive(Component)]
pub struct TavernTrack {
    pub slot: PlayerSlot,
    /// The instrument, the start and the level: another track when one of
    /// them changes.
    of: (String, u64, u8),
    /// The next event of the run to show.
    next: u32,
}

/// Everything drawn for one player's track.
#[derive(Component)]
struct TavernOwned(PlayerSlot);

#[derive(Component)]
struct TavernCamera(PlayerSlot);

#[derive(Component)]
struct TavernPanel(PlayerSlot);

#[derive(Component)]
struct TavernWords(PlayerSlot);

/// The row of the lanes' names.
#[derive(Component)]
struct LaneRow(PlayerSlot);

/// The size of a lane's name, which is also its button for a finger.
const LANE_KEY: Vec2 = Vec2::new(44.0, 34.0);

/// The name of a control on the device that the player holds.
#[derive(Component)]
struct ControlName(PlayerSlot, (KeyCode, GamepadButton));

#[derive(Component, Clone, Copy)]
enum TavernButton {
    Lane(u8),
    Leave,
}

/// The song of the stage where a player of this machine plays.
#[derive(Resource, Default)]
struct TavernSound {
    band: String,
    load: Option<SongLoad>,
    tape: Option<Arc<Tape>>,
    /// The layer of each track of the tape.
    layers: Vec<String>,
}

/// What this machine last sent for each of its seats.
#[derive(Default)]
struct Sent {
    down: u8,
    /// Pressed, and not yet down in the simulation.
    waiting: u8,
    setup: bool,
    owned: bool,
}

pub struct TavernPlugin;

impl Plugin for TavernPlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<NoteHighwayPlugin>() {
            app.add_plugins(NoteHighwayPlugin);
        }
        if !app.world().contains_resource::<Choices>() {
            app.insert_resource(Choices::load());
        }
        app.init_resource::<TavernSound>();
        app.add_systems(
            Update,
            (
                press_on_the_stage.after(ambition_platformer2d::input::InputSet::ResolveContext),
                (show_the_tracks, hear_the_song, write_the_score, name_the_controls).chain().before(HighwaySystems::Play),
            )
                .run_if(a_song_is_here),
        );
    }
}

fn a_song_is_here(songs: Option<Res<BandSongs>>, tracks: Query<(), With<TavernOwned>>, sound: Res<TavernSound>) -> bool {
    songs.is_some_and(|songs| !songs.0.is_empty()) || !tracks.is_empty() || !sound.band.is_empty()
}

/// The song that `slot` plays in, and its place in it.
fn part_of<'a>(slot: PlayerSlot, seated: &Query<(&AtActivity, &DrivingParticipant)>, songs: &'a BandSongs) -> Option<(&'a str, &'a BandSong, &'a BandPlayer)> {
    let claim = seat_of(slot, seated)?;
    let (id, song) = songs.0.get_key_value(claim.activity.strip_prefix("song.")?)?;
    let player = song.players.iter().find(|player| player.seat == claim.seat)?;
    Some((id, song, player))
}

/// Send the lanes that each player holds.
#[allow(clippy::too_many_arguments)]
fn press_on_the_stage(
    songs: Option<Res<BandSongs>>,
    seated: Query<(&AtActivity, &DrivingParticipant)>,
    local: Option<Res<ambition_platformer2d::rollback::LocalPlayers>>,
    contexts: Option<Res<SeatInputContexts>>,
    presses: Option<ResMut<SeatActivityPresses>>,
    owners: SeatDeviceOwners,
    keys: Option<Res<ButtonInput<KeyCode>>>,
    pads: Query<(Entity, &Gamepad)>,
    choices: Res<Choices>,
    buttons: Query<(Entity, &Interaction, Ref<Interaction>, &TavernButton)>,
    parents: Query<&ChildOf>,
    panels: Query<&TavernPanel>,
    mut sent: Local<BTreeMap<u8, Sent>>,
) {
    let (Some(songs), Some(contexts), Some(mut presses)) = (songs, contexts, presses) else { return };
    let mut playing = BTreeSet::new();
    for slot in local_slots(local.as_deref()) {
        let Some((_, _, player)) = part_of(slot, &seated, &songs) else { continue };
        playing.insert(slot.0);
        let state = sent.entry(slot.0).or_default();
        if !state.setup {
            state.setup = true;
            presses.press(slot, Ask::Setup { level: choices.level, timing: choices.timing }.press());
            continue;
        }
        // The press that closed a menu is not a note.
        let owns = contexts.for_seat(slot.0).owner() == Some(ACTIVITY_CONTEXT);
        let reads = owns && std::mem::replace(&mut state.owned, owns);
        state.owned = owns;
        let keyboard = keys.as_deref().filter(|_| owners.keyboard_seat() == Some(slot.0));
        let mine: Vec<&Gamepad> = pads.iter().filter(|(pad, _)| owners.pad_seat(*pad) == Some(slot.0)).map(|(_, pad)| pad).collect();
        let is_down = |key: KeyCode, button: GamepadButton| keyboard.is_some_and(|keys| keys.pressed(key)) || mine.iter().any(|pad| pad.pressed(button));
        let went_down = |key: KeyCode, button: GamepadButton| keyboard.is_some_and(|keys| keys.just_pressed(key)) || mine.iter().any(|pad| pad.just_pressed(button));
        let (mut down, mut pressed, mut leaves, mut star) = (0u8, 0u8, false, false);
        if reads {
            for (lane, (key, button)) in KEYS.into_iter().zip(PADS).enumerate() {
                down |= u8::from(is_down(key, button)) << lane;
                pressed |= u8::from(went_down(key, button)) << lane;
            }
            leaves = went_down(LEAVE.0, LEAVE.1);
            star = went_down(STAR.0, STAR.1);
            for (entity, interaction, changed, button) in &buttons {
                let owner = parents.iter_ancestors(entity).find_map(|above| panels.get(above).ok());
                if owner.is_none_or(|panel| panel.0 != slot) || *interaction != Interaction::Pressed {
                    continue;
                }
                match button {
                    TavernButton::Lane(lane) => {
                        down |= 1 << lane;
                        pressed |= u8::from(changed.is_changed()) << lane;
                    }
                    TavernButton::Leave => leaves |= changed.is_changed(),
                }
            }
        }
        if leaves {
            presses.press(slot, ActivityPress::LEAVE);
            continue;
        }
        if star {
            presses.press(slot, Ask::Star.press());
            continue;
        }
        // A tap shorter than a tick stays down until the simulation has it.
        state.waiting = (state.waiting | pressed) & !player.down;
        let want = down | state.waiting;
        if want != state.down || want != player.down {
            presses.press(slot, Ask::Hands(want).press());
            state.down = want;
        }
    }
    sent.retain(|slot, _| playing.contains(slot));
}

/// A player's part of the screen.
fn view_of(surface: &ParticipantSurface, slot: PlayerSlot) -> Rect {
    let own = surface.display_rect_for(Some(InputOwner::Participant(ParticipantId(slot.0))));
    own.filter(|_| surface.view_count() > 1).unwrap_or_else(|| surface.display_rect())
}

/// Where the track is in the player's part of the screen: the lower part,
/// over the names of the lanes.
fn track_rect(surface: &ParticipantSurface, slot: PlayerSlot) -> Rect {
    let whole = view_of(surface, slot);
    Rect::new(whole.min.x, whole.max.y - whole.height() * SHARE, whole.max.x, whole.max.y - STRIP)
}

/// The track's place, as a camera's viewport.
fn viewport(surface: &ParticipantSurface, slot: PlayerSlot, target: UVec2) -> Option<Viewport> {
    let display = surface.display_rect();
    let size = display.size().max(Vec2::ONE);
    let rect = track_rect(surface, slot);
    let scale = target.as_vec2() / size;
    let min = ((rect.min - display.min) * scale).round().max(Vec2::ZERO).as_uvec2();
    let max = ((rect.max - display.min) * scale).round().as_uvec2().min(target);
    let physical_size = max.checked_sub(min).filter(|size| size.x > 0 && size.y > 0)?;
    Some(Viewport { physical_position: min, physical_size, ..default() })
}

/// Build and feed the track of each player here, and take down those of
/// players who left.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn show_the_tracks(
    mut commands: Commands,
    time: Res<Time>,
    songs: Option<Res<BandSongs>>,
    seated: Query<(&AtActivity, &DrivingParticipant)>,
    local: Option<Res<ambition_platformer2d::rollback::LocalPlayers>>,
    contexts: Option<Res<SeatInputContexts>>,
    choices: Res<Choices>,
    surface: ParticipantSurface,
    scope: LiveSessionScope,
    fonts: Option<Res<UiFonts>>,
    owned: Query<(Entity, &TavernOwned)>,
    mut tracks: Query<(Entity, &mut TavernTrack, &mut Highway, &mut HighwayClock)>,
    mut cameras: Query<(&mut Camera, &TavernCamera)>,
    mut panels: Query<(&mut Node, &mut Visibility, &TavernPanel)>,
    mut events: MessageWriter<HighwayEvent>,
) {
    let empty = BandSongs::default();
    let songs = songs.as_deref().unwrap_or(&empty);
    let mut wanted = BTreeMap::new();
    for slot in local_slots(local.as_deref()) {
        if let Some((_, song, player)) = part_of(slot, &seated, songs) {
            if wanted.len() < ACTIVITY_VIEWS {
                wanted.insert(slot.0, (song, player));
            }
        }
    }
    let key = |player: &BandPlayer| (player.slot.clone(), player.from.to_bits(), player.level as u8);
    let mut shown = BTreeSet::new();
    for (entity, mut track, mut highway, mut clock) in &mut tracks {
        let Some((song, player)) = wanted.get(&track.slot.0).filter(|(_, player)| key(player) == track.of) else {
            for (owned, _) in owned.iter().filter(|(_, owner)| owner.0 == track.slot) {
                commands.entity(owned).try_despawn();
            }
            continue;
        };
        shown.insert(track.slot.0);
        let told = song.now() - player.late;
        let dt = time.delta_secs_f64();
        clock.0 = follow(clock.0 + dt, told, dt);
        highway.run = player.run.clone();
        for (serial, event) in player.events.iter().filter(|(serial, _)| *serial >= track.next) {
            events.write(HighwayEvent { highway: entity, event: *event });
            debug_assert!(*serial < u32::MAX);
        }
        track.next = player.events.last().map_or(track.next, |(serial, _)| track.next.max(serial + 1));
    }
    for (mut camera, of) in &mut cameras {
        if let Some(target) = camera.physical_target_size() {
            let next = viewport(&surface, of.0, target);
            let place = |viewport: &Option<Viewport>| viewport.as_ref().map(|v| (v.physical_position, v.physical_size));
            if place(&camera.viewport) != place(&next) {
                camera.viewport = next;
            }
        }
        // A menu over the song is drawn alone.
        let open = contexts.as_ref().is_none_or(|contexts| contexts.for_seat(of.0 .0).owner() == Some(ACTIVITY_CONTEXT));
        if camera.is_active != open {
            camera.is_active = open;
        }
    }
    for (mut node, mut visibility, panel) in &mut panels {
        let mut next = node.clone();
        surface.place(&mut next, view_of(&surface, panel.0));
        node.set_if_neq(next);
        let open = contexts.as_ref().is_none_or(|contexts| contexts.for_seat(panel.0 .0).owner() == Some(ACTIVITY_CONTEXT));
        visibility.set_if_neq(if open { Visibility::Inherited } else { Visibility::Hidden });
    }
    let Some(scope) = scope.get() else { return };
    for (slot, (song, player)) in wanted.iter().filter(|(slot, _)| !shown.contains(slot)) {
        // The one that a change took down goes in this frame's commands.
        if tracks.iter().any(|(_, track, ..)| track.slot.0 == *slot) {
            continue;
        }
        let slot = PlayerSlot(*slot);
        let layer = RenderLayers::layer(ACTIVITY_RENDER_LAYER + usize::from(slot.0) % ACTIVITY_VIEWS);
        let owned = TavernOwned(slot);
        commands.spawn_in_session(scope, (
            owned,
            TavernTrack { slot, of: key(player), next: player.events.last().map_or(0, |(serial, _)| serial + 1) },
            Name::new("tavern note highway"),
            Highway { run: player.run.clone() },
            HighwayClock(song.now() - player.late),
            HighwayFollows,
            choices.look.highway(),
            layer.clone(),
        ));
        commands.spawn_in_session(scope, (
            TavernOwned(slot),
            TavernCamera(slot),
            Name::new("tavern track camera"),
            Camera3d::default(),
            Camera { order: ACTIVITY_CAMERA_ORDER + 2 * slot.0 as isize, clear_color: ClearColorConfig::None, ..default() },
            Projection::Perspective(PerspectiveProjection { fov: FIELD_OF_VIEW.to_radians(), near: 0.1, far: 200.0, ..default() }),
            Tonemapping::None,
            AmbientLight { color: Color::srgb(1.0, 0.92, 0.8), brightness: 260.0, ..default() },
            Transform::from_xyz(0.0, 4.7, 5.0).looking_at(Vec3::new(0.0, 0.0, -7.0), Vec3::Y),
            layer.clone(),
        ));
        commands.spawn_in_session(scope, (
            TavernOwned(slot),
            DirectionalLight { illuminance: 5200.0, color: Color::srgb(1.0, 0.95, 0.86), ..default() },
            Transform::from_xyz(-3.0, 9.0, 6.0).looking_at(Vec3::new(0.0, 0.0, -4.0), Vec3::Y),
            layer,
        ));
        spawn_panel(&mut commands, scope, slot, fonts.as_deref());
    }
}

/// The score, the lanes' buttons and the way out.
fn spawn_panel(commands: &mut Commands, scope: ambition_platformer2d::platformer::lifecycle::SessionScopeId, slot: PlayerSlot, fonts: Option<&UiFonts>) {
    let font = |size: f32, weight| fonts.map_or_else(|| TextFont { font_size: FontSize::Px(size), ..default() }, |fonts| fonts.text_font(size, weight));
    let colors = bevy_note_highway::HighwayLook::default().lanes;
    commands
        .spawn_in_session(scope, (
            TavernOwned(slot),
            TavernPanel(slot),
            Name::new("Tavern Song Panel"),
            ZIndex(45),
            Node { flex_direction: FlexDirection::Column, justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, padding: UiRect::new(Val::Px(10.0), Val::Px(10.0), Val::Px(BELOW_THE_VITALS), Val::Px((STRIP - LANE_KEY.y) * 0.5)), ..default() },
        ))
        .with_children(|panel| {
            // The way out is with the score, and the lanes' names stay under
            // their lanes.
            panel.spawn(Node { column_gap: Val::Px(8.0), align_items: AlignItems::Center, ..default() }).with_children(|top| {
                top.spawn((
                    Node { padding: UiRect::axes(Val::Px(12.0), Val::Px(6.0)), border_radius: BorderRadius::all(Val::Px(8.0)), ..default() },
                    BackgroundColor(PLATE),
                ))
                .with_child((TavernWords(slot), Text::default(), font(16.0, UiFontWeight::Semibold), TextColor(INK)));
                top.spawn((
                    Button,
                    TavernButton::Leave,
                    Node { padding: UiRect::axes(Val::Px(12.0), Val::Px(7.0)), border_radius: BorderRadius::all(Val::Px(8.0)), ..default() },
                    BackgroundColor(PLATE),
                ))
                .with_child((ControlName(slot, LEAVE), Text::default(), font(14.0, UiFontWeight::Regular), TextColor(INK)));
            });
            panel.spawn((LaneRow(slot), Node { align_items: AlignItems::Center, ..default() })).with_children(|row| {
                for lane in 0..KEYS.len() {
                    row.spawn((
                        Button,
                        TavernButton::Lane(lane as u8),
                        Node {
                            width: Val::Px(LANE_KEY.x),
                            height: Val::Px(LANE_KEY.y),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            border: UiRect::all(Val::Px(2.0)),
                            border_radius: BorderRadius::all(Val::Px(8.0)),
                            ..default()
                        },
                        BackgroundColor(PLATE),
                        BorderColor::all(colors[lane]),
                    ))
                    .with_child((ControlName(slot, (KEYS[lane], PADS[lane])), Text::default(), font(15.0, UiFontWeight::Semibold), TextColor(INK)));
                }
            });
        });
}

/// Name each control on the device that its player holds, and put each lane's
/// name under its lane.
fn name_the_controls(
    surface: ParticipantSurface,
    devices: Option<Res<SeatActiveDevices>>,
    mut names: Query<(&ControlName, &mut Text)>,
    mut rows: Query<(&LaneRow, &mut Node)>,
) {
    for (ControlName(slot, (key, button)), mut text) in &mut names {
        let name = match devices.as_ref().map(|devices| devices.for_seat(slot.0)).unwrap_or_default() {
            ActiveDevice::Keyboard | ActiveDevice::Mouse => PhysicalControl::Key(*key).label(),
            ActiveDevice::Gamepad(style) => PhysicalControl::Button(*button).label_for(style),
            // The button is its own name for a finger.
            ActiveDevice::Touch => String::new(),
        };
        let name = match (*key == LEAVE.0, name.is_empty()) {
            (true, true) => "Leave".to_owned(),
            (true, false) => format!("Leave  [{name}]"),
            _ => name,
        };
        if text.0 != name {
            text.0 = name;
        }
    }
    for (row, mut node) in &mut rows {
        let gap = Val::Px((track_rect(&surface, row.0).height() * LANE_STEP - LANE_KEY.x).max(4.0));
        if node.column_gap != gap {
            node.column_gap = gap;
        }
    }
}

fn instrument(slot: &str) -> &str {
    slot.rsplit('_').next().unwrap_or(slot)
}

fn write_the_score(songs: Option<Res<BandSongs>>, seated: Query<(&AtActivity, &DrivingParticipant)>, mut words: Query<(&TavernWords, &mut Text)>) {
    let Some(songs) = songs else { return };
    for (of, mut text) in &mut words {
        let Some((_, song, player)) = part_of(of.0, &seated, &songs) else { continue };
        let run = &player.run;
        let next = if let Some(result) = song.result {
            let share = 100 * run.hits() / (run.hits() + run.misses()).max(1);
            format!("The band was {result}.  You hit {share}% of the {} notes, and scored {}.", instrument(&player.slot), run.score())
        } else if song.now() < player.from {
            format!("On the {}: you come in in {:.0}", instrument(&player.slot), (player.from - song.now()).ceil())
        } else {
            format!("{}   x{}   streak {}   score {}", instrument(&player.slot), run.multiplier(), run.streak(), run.score())
        };
        if text.0 != next {
            text.0 = next;
        }
    }
}

/// Play the song where the simulation has it, with each instrument that its
/// players hit.
#[allow(clippy::too_many_arguments)]
fn hear_the_song(
    mut commands: Commands,
    time: Res<Time<Real>>,
    songs: Option<Res<BandSongs>>,
    bands: Option<Res<Bands>>,
    seated: Query<(&AtActivity, &DrivingParticipant)>,
    local: Option<Res<ambition_platformer2d::rollback::LocalPlayers>>,
    mut sound: ResMut<TavernSound>,
    mut deck: Option<ResMut<Deck>>,
    (mode, mix): (Option<Res<AudioOutputMode>>, Option<Res<MusicMix>>),
    (server, catalog, sources): (Option<Res<AssetServer>>, Option<Res<Platformer2dAssetCatalog>>, Option<ResMut<Assets<AudioSource>>>),
    device: Option<NonSendMut<AudioOutput>>,
    rooms: LiveRooms,
    musicians: Query<(Entity, Option<&FurnitureUse>, Option<&PlayingItem>), Or<(With<FurnitureUse>, With<PlayingItem>)>>,
    mut room_music: Option<ResMut<LiveRoomMusic>>,
    mut sfx: SfxWriter,
    mut heard: Local<(BTreeMap<String, bool>, BTreeMap<(String, u8), u32>, u32)>,
) {
    let songs = songs.as_deref();
    let here = songs.and_then(|songs| {
        local_slots(local.as_deref()).find_map(|slot| part_of(slot, &seated, songs)).map(|(id, song, _)| (id.to_owned(), song))
    });
    let def = here.as_ref().and_then(|(id, _)| bands.as_ref()?.get(id));
    let (Some((id, song)), Some(def)) = (here, def) else {
        if !sound.band.is_empty() {
            *sound = TavernSound::default();
            commands.remove_resource::<Deck>();
            *heard = default();
        }
        if let Some(music) = room_music.as_mut().filter(|music| !music.taken.is_empty()) {
            music.taken.clear();
        }
        return;
    };
    // The band's own music stops in the room where the song plays.
    let stage = musicians.iter().filter_map(|(body, seat, item)| {
        let slot = seat.and_then(|seat| seat.performance().map(|(slot, _)| slot)).or_else(|| item.and_then(PlayingItem::playing_at))?;
        def.parts.get(slot).map(|layer| (rooms.of(body), layer.clone()))
    });
    let (mut taken, mut with) = (BTreeSet::new(), BTreeSet::new());
    for (room, layer) in stage {
        taken.extend(room.map(|room| room.ordinal()));
        with.insert(layer);
    }
    if let Some(music) = room_music.as_mut().filter(|music| !taken.is_empty() && music.taken != taken) {
        music.taken = taken;
    }
    for player in &song.players {
        with.extend(def.parts.get(&player.slot).cloned());
    }

    if sound.band != id || song.ticks < heard.2 {
        commands.remove_resource::<Deck>();
        let layers: Vec<String> = def.parts.values().cloned().collect();
        let sounds = mode.is_some_and(|mode| mode.emits_to_device()) && server.is_some() && sources.is_some();
        *sound = TavernSound {
            band: id,
            load: sounds.then(|| SongLoad::of_layers(&def.song, &def.section, &layers, song.duration)),
            tape: None,
            layers,
        };
        *heard = default();
        heard.2 = song.ticks;
        return;
    }
    heard.2 = song.ticks;
    if let (Some(load), Some(server), Some(mut sources)) = (&mut sound.load, server, sources) {
        load.advance(&server, catalog.as_deref(), &mut sources);
        if load.is_done() {
            sound.tape = sound.load.take().map(|load| Arc::new(load.finish().0));
        }
    }

    // What each player did since the last frame. A hit by any player of an
    // instrument lets it sound. Each miss sounds.
    let (parts, told, _) = &mut *heard;
    let mut missed = false;
    for player in &song.players {
        let Some(layer) = def.parts.get(&player.slot) else { continue };
        let next = told.entry((layer.clone(), player.seat)).or_insert(0);
        let mut last = None;
        for (serial, event) in player.events.iter().filter(|(serial, _)| *serial >= *next) {
            last = Some(*serial);
            match event {
                RunEvent::Hit { .. } => {
                    parts.insert(layer.clone(), true);
                }
                RunEvent::Missed { .. } | RunEvent::Dropped { .. } => {
                    missed = true;
                    // It stops unless another player of it still hits.
                    let another = song.players.iter().any(|other| other.seat != player.seat && other.slot == player.slot && other.run.streak() > 0);
                    if !another {
                        parts.insert(layer.clone(), false);
                    }
                }
                _ => {}
            }
        }
        *next = last.map_or(*next, |last| last + 1);
    }
    if missed {
        sfx.write(SfxMessage::PlayWithGain { id: SfxId::from_static(MISS_CUE), emitter: SfxEmitter::Global, gain: 0.8 });
    }

    let volume = mix.as_ref().map_or(1.0, |mix| mix.effective_music());
    let now = song.now();
    let near = deck.as_mut().is_some_and(|deck| {
        let at = deck.advance(time.delta_secs_f64());
        (at - now).abs() <= DRIFT || now >= song.duration
    });
    if !near {
        let next = sound.tape.clone().zip(device).and_then(|(tape, mut device)| Deck::play(tape, now, volume, &mut device));
        match next {
            Some(next) => commands.insert_resource(next),
            None => commands.remove_resource::<Deck>(),
        }
        return;
    }
    if let Some(deck) = &deck {
        deck.set_volume(volume);
        let on = sound.layers.iter().enumerate().fold(0, |on, (track, layer)| {
            let sounds = with.contains(layer) && parts.get(layer).copied().unwrap_or(true);
            on | u32::from(sounds) << track
        });
        deck.set_tracks(on);
    }
}
