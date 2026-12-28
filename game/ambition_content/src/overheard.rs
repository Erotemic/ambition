//! Overheard conversations: people nearby talking to each other, which the
//! player hears without stopping to listen.
//!
//! The tier between a bark and a conversation. A bark is one line from one
//! body; a conversation takes control. An overheard scene is an exchange
//! between characters standing near each other, played line by line when the
//! player comes within earshot of every speaker, each alive. Each line is shown in the
//! dialogue box itself (portrait, name, typed-out words: [`OverheardView`]),
//! without a hold. A speaker can offer a way to join through Interact. Walk away and
//! the scene stops; come back and it starts again. A scene heard to the end is
//! not played again this session, unless it states `repeat_after`: idle talk
//! that goes round while the player stays ([`next_scene`]).
//!
//! In a gallery (the Hall of Characters) the exhibits stand close on every
//! shelf, so earshot alone started scenes all over the room: there a scene
//! starts only while the player stands in front of one of its speakers
//! ([`stands_in_front`]; Jon, 2026-12-21).
//!
//! The listener is the body that this machine's first view looks at, so a
//! guest hears the people in its own room ([`listener`]).
//!
//! The scenes are authored in `assets/data/overheard.ron`. Presentation only:
//! nothing here is simulation state, holds a body, or writes a flag.

use ambition_platformer2d::characters::actor::{BodyHealth, CharacterForm};
use ambition_platformer2d::engine_core as ae;
use ambition_platformer2d_shared_tangle::lifecycle::{ActiveSessionScope, InRoomInstance, SessionScopeId};
use ambition_platformer2d_interaction::{InteractOperation, InteractSelection};
use ambition_persistence::save::AmbitionGameSave;
use ambition_sim_view::talking::TalkingBodies;
use ambition_sim_view::local_view::{LocalView, LocalViewId, ResolvedViewSubject};
use bevy::prelude::*;
use serde::Deserialize;

/// One authored exchange.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OverheardScene {
    /// Names the scene, for the once-per-session memory and the logs.
    pub id: String,
    /// The characters who must all be present, in one room, for it to play.
    pub speakers: Vec<String>,
    /// How near the player must be to every speaker, in px.
    #[serde(default = "default_earshot")]
    pub earshot: f32,
    /// Story facts that permit or end the exchange.
    #[serde(default)]
    pub requires: Vec<String>,
    #[serde(default)]
    pub unless: Vec<String>,
    /// Each speaker has a Talk entry that continues this exchange.
    #[serde(default)]
    pub joinable: bool,
    /// How quickly the lines follow each other: the time a typed-out line
    /// stays up is divided by this. The typing speed is the player's setting.
    #[serde(default = "default_pace")]
    pub pace: f32,
    /// Seconds after its end when the scene can play again. `None`: once in a
    /// session.
    #[serde(default)]
    pub repeat_after: Option<f32>,
    /// The lines in order: `(speaker character id, words)`.
    pub lines: Vec<(String, String)>,
}

fn default_earshot() -> f32 {
    300.0
}

fn default_pace() -> f32 {
    1.0
}

/// How near a speaker the player stands to be in front of it, in px: about a
/// body's width to either side, and on its floor.
const IN_FRONT: Vec2 = Vec2::new(64.0, 48.0);

/// Whether the player at `me` stands in front of a speaker at `speaker`.
fn stands_in_front(me: Vec2, speaker: Vec2) -> bool {
    let apart = (me - speaker).abs();
    apart.x <= IN_FRONT.x && apart.y <= IN_FRONT.y
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct OverheardFile {
    scenes: Vec<OverheardScene>,
}

/// The authored scenes.
#[derive(Resource, Clone, Debug, Default)]
pub struct OverheardScenes(pub Vec<OverheardScene>);

/// The scenes heard to the end this session, and the one playing.
#[derive(Resource, Debug, Default)]
pub struct OverheardPlayback {
    session: Option<SessionScopeId>,
    /// Seconds of this session, the pause menu not included.
    clock: f32,
    /// Each scene heard to the end, and the `clock` of its last end.
    heard: Heard,
    playing: Option<Playing>,
}

type Heard = std::collections::BTreeMap<String, f32>;

/// The scene to start at `now`, of those that `can_play`: the first one not
/// heard yet, or else the repeating one that ended the longest ago and has
/// waited its `repeat_after`. Thus each scene is heard before one repeats.
fn next_scene(
    scenes: &[OverheardScene],
    heard: &Heard,
    now: f32,
    can_play: impl Fn(&OverheardScene) -> bool,
) -> Option<usize> {
    let ready = |scene: &OverheardScene| match (heard.get(&scene.id), scene.repeat_after) {
        (None, _) => Some(f32::NEG_INFINITY),
        (Some(ended), Some(wait)) if now - ended >= wait => Some(*ended),
        _ => None,
    };
    scenes
        .iter()
        .enumerate()
        .filter_map(|(index, scene)| Some((index, ready(scene)?)))
        .filter(|(index, _)| can_play(&scenes[*index]))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(index, _)| index)
}

#[derive(Debug)]
struct Playing {
    scene: usize,
    /// The line shown: `None` before the first.
    line: Option<usize>,
    /// Seconds the shown line has been up.
    elapsed: f32,
    /// Seconds it stays up, its typing included.
    seconds: f32,
}

/// The line and whether Interact selects a speaker who can continue it.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct OverheardView(pub ambition_sim_view::DialogView, pub bool);

/// How long a line stays up after it is typed out: long enough to read it.
fn reading_seconds(words: &str) -> f32 {
    1.8 + 0.055 * words.chars().count() as f32
}

/// The scenes compiled into the game from `assets/data/overheard.ron`: they
/// are not read from the selected content pack and do not reload with it. A
/// malformed file is a content error, reported once.
pub fn embedded_scenes() -> OverheardScenes {
    match ron::from_str::<OverheardFile>(include_str!("../assets/data/overheard.ron")) {
        Ok(file) => OverheardScenes(file.scenes),
        Err(error) => {
            error!("assets/data/overheard.ron does not parse: {error}");
            OverheardScenes::default()
        }
    }
}

pub struct OverheardPlugin;

impl Plugin for OverheardPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(embedded_scenes())
            .init_resource::<OverheardPlayback>()
            .init_resource::<OverheardView>()
            .add_systems(Update, play_overheard_scenes);
    }
}

/// Start a scene when the player is within earshot of all its speakers, play
/// its lines on their typing and reading time, and stop when the player walks
/// away or a conversation opens. The pause menu hides the line and holds it.
#[allow(clippy::too_many_arguments)]
pub(crate) fn play_overheard_scenes(
    (time, mode): (Res<Time>, Option<Res<State<ambition_platformer2d_shared_tangle::schedule::GameMode>>>),
    session: Option<Res<ActiveSessionScope>>,
    save: Option<Res<AmbitionGameSave>>,
    selection: Option<Res<InteractSelection>>,
    history: Option<ResMut<ambition_dialog::RecentDialogue>>,
    scenes: Res<OverheardScenes>,
    voice_catalog: Option<Res<ambition_sfx::voice::DialogueVoiceCatalog>>,
    sound: Option<ambition_sfx::SfxWriter>,
    (mut playback, mut talking): (ResMut<OverheardPlayback>, ResMut<TalkingBodies>),
    mut view: ResMut<OverheardView>,
    (views, primary, placed): (
        Query<(&LocalViewId, &ResolvedViewSubject), With<LocalView>>,
        Query<Entity, ambition_platformer2d_shared_tangle::markers::PrimaryPlayerOnly>,
        Query<(Entity, &ae::BodyKinematics, Option<&InRoomInstance>)>,
    ),
    bodies: Query<(Entity, &CharacterForm, &ae::BodyKinematics, Option<&InRoomInstance>, Option<&BodyHealth>)>,
    conversation: Option<Res<ambition_conversation::ActiveConversation>>,
    cast: ambition_platformer2d::characters::prepared::SessionCast,
    settings: ambition_platformer2d_world::governing_rules::RulesOf<ambition_dialog::DialogSettings>,
    rooms: ambition_platformer2d_world::rooms::LiveRoomSpecs,
) {
    if mode.is_some_and(|mode| *mode.get() == ambition_platformer2d_shared_tangle::schedule::GameMode::Paused) {
        view.set_if_neq(OverheardView::default());
        return;
    }
    let session = session.and_then(|scope| scope.current());
    let listener = listener(&views, &primary).and_then(|body| placed.get(body).ok());
    let gallery = listener
        .and_then(|(entity, _, _)| rooms.spec_of(entity))
        .is_some_and(|room| room.metadata.gallery);
    if playback.session != session {
        *playback = OverheardPlayback { session, ..default() };
    }
    playback.clock += time.delta_secs();
    let shown = show_overheard_line(
        &time, &scenes, &mut playback, &mut talking, listener, &bodies, conversation.as_deref(), &cast, &settings, gallery,
        save.as_deref(), selection.as_deref(), history, voice_catalog.as_deref(), sound,
    );
    let shown = shown.unwrap_or_default();
    if *view != shown {
        *view = shown;
    }
}

/// The body that hears: the one the first local view looks at, or the first
/// player's where no view names one.
fn listener(
    views: &Query<(&LocalViewId, &ResolvedViewSubject), With<LocalView>>,
    primary: &Query<Entity, ambition_platformer2d_shared_tangle::markers::PrimaryPlayerOnly>,
) -> Option<Entity> {
    views
        .iter()
        .min_by_key(|(id, _)| **id)
        .and_then(|(_, subject)| subject.0)
        .or_else(|| primary.iter().next())
}

/// Advance the scene playing, and the line it shows now.
#[allow(clippy::too_many_arguments)]
fn show_overheard_line(
    time: &Time,
    scenes: &OverheardScenes,
    playback: &mut OverheardPlayback,
    talking: &mut TalkingBodies,
    listener: Option<(Entity, &ae::BodyKinematics, Option<&InRoomInstance>)>,
    bodies: &Query<(Entity, &CharacterForm, &ae::BodyKinematics, Option<&InRoomInstance>, Option<&BodyHealth>)>,
    conversation: Option<&ambition_conversation::ActiveConversation>,
    cast: &ambition_platformer2d::characters::prepared::SessionCast,
    settings: &ambition_platformer2d_world::governing_rules::RulesOf<ambition_dialog::DialogSettings>,
    gallery: bool,
    save: Option<&AmbitionGameSave>,
    selection: Option<&InteractSelection>,
    history: Option<ResMut<ambition_dialog::RecentDialogue>>,
    voice_catalog: Option<&ambition_sfx::voice::DialogueVoiceCatalog>,
    sound: Option<ambition_sfx::SfxWriter>,
) -> Option<OverheardView> {
    let (player_entity, me, my_room) = listener?;
    let room = my_room.map(|room| room.0);
    // A conversation the player is in has the floor, and its box the top of
    // the screen.
    if conversation.is_some_and(|conversation| conversation.is_live()) {
        playback.playing = None;
        return None;
    }
    let policy = settings.of(player_entity).copied().unwrap_or_default();
    let reveal = policy.text_reveal;
    let speaker_at = |id: &str| {
        bodies
            .iter()
            .filter(|(_, form, _, body_room, health)| {
                form.id() == id && body_room.map(|r| r.0) == room && health.is_none_or(|health| health.alive())
            })
            .map(|(body, _, kin, ..)| (body, *kin))
            .min_by(|(_, a), (_, b)| a.pos.distance(me.pos).total_cmp(&b.pos.distance(me.pos)))
    };
    let within = |scene: &OverheardScene, reach: f32| {
        let set = |id: &String| save.is_some_and(|save| save.data().flag(id));
        scene.requires.iter().all(set) && !scene.unless.iter().any(set) && scene
            .speakers
            .iter()
            .all(|id| speaker_at(id).is_some_and(|(_, kin)| kin.pos.distance(me.pos) <= reach))
    };
    // The scene playing goes on while the player stays near; a step away
    // ends it.
    if let Some(playing) = playback.playing.as_ref() {
        let scene = &scenes.0[playing.scene];
        if !within(scene, scene.earshot * 1.5) {
            playback.playing = None;
        }
    }
    if playback.playing.is_none() {
        let next = next_scene(&scenes.0, &playback.heard, playback.clock, |scene| {
            !scene.lines.is_empty()
                && within(scene, scene.earshot)
                && (!gallery || scene.speakers.iter().any(|id| {
                    speaker_at(id).is_some_and(|(_, kin)| stands_in_front(me.pos, kin.pos))
                }))
        });
        if let Some(scene) = next {
            playback.playing = Some(Playing { scene, line: None, elapsed: 0.0, seconds: 0.0 });
        }
    }
    let mut playing = playback.playing.take()?;
    let scene = &scenes.0[playing.scene];
    let previous_elapsed = playing.elapsed;
    playing.elapsed += time.delta_secs();
    let new_line = playing.line.is_none() || playing.elapsed >= playing.seconds;
    if new_line {
        let next = playing.line.map_or(0, |line| line + 1);
        let Some((_, words)) = scene.lines.get(next) else {
            playback.heard.insert(scene.id.clone(), playback.clock);
            return None;
        };
        playing.line = Some(next);
        playing.elapsed = 0.0;
        playing.seconds = reveal.duration(words) + reading_seconds(words) / scene.pace;
    }
    let index = playing.line.expect("a line is shown");
    let (speaker, words) = &scene.lines[index];
    let name = cast
        .get()
        .and_then(|cast| cast.get(speaker))
        .map(|character| character.display_name.clone())
        .unwrap_or_else(|| speaker.clone());
    // A repeat is not new to the history, and would push other talk out of it.
    if let Some(mut history) = history.filter(|_| new_line && !playback.heard.contains_key(&scene.id)) {
        history.scene_line(
            ambition_input::ParticipantId::PRIMARY.0,
            (time.elapsed().as_micros() as u64, room.map(|r| r.ordinal()), &scene.id, index),
            &name, words,
        );
    }
    // The normal Talk operation owns the press, including the first held line.
    let can_join = scene.joinable && selection
        .and_then(|s| s.of(player_entity))
        .filter(|s| s.operation == InteractOperation::Talk)
        .and_then(|s| bodies.get(s.target?).ok())
        .is_some_and(|(_, form, ..)| scene.speakers.iter().any(|id| id == form.id()));
    let body = reveal.visible_text(words, playing.elapsed).to_owned();
    let total = words.chars().count();
    let before = if new_line { 0 } else { reveal.visible_chars(total, previous_elapsed) };
    if let Some((body_that_speaks, _)) = speaker_at(speaker) {
        talking.letters_shown(body_that_speaks, "talk", body.chars().count().saturating_sub(before));
    }
    // A new line starts at zero. A pause or instant reveal has no typing interval.
    if let Some(mut sfx) = sound.filter(|_| policy.speech_blips && !new_line && time.delta_secs() > 0.0) {
        let cue = ambition_dialog::typewriter_blip(
            voice_catalog, speaker, &scene.id, ambition_dialog::DialogSpeechStyle::Normal,
            words, before, body.chars().count(),
        );
        if let Some((id, source)) = cue.and_then(|id| speaker_at(speaker).map(|(_, source)| (id, source))) {
            let pos = source.pos;
            sfx.in_space(room.map(|room| ambition_sfx::SfxSpace(room.ordinal())))
                .write(ambition_sfx::SfxMessage::Play {
                    id,
                    emitter: ambition_sfx::SfxEmitter::point(Vec2::new(pos.x, pos.y)),
                });
        }
    }
    playback.playing = Some(playing);
    Some(OverheardView(ambition_sim_view::DialogView {
        active: true,
        dialogue_id: scene.id.clone(),
        speaker_character_id: speaker.clone(),
        speaker_label: name.clone(),
        conversation_label: name,
        body,
        ..Default::default()
    }, can_join))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// In front of a speaker is beside it on its floor, not on the shelf
    /// above or a few exhibits along.
    #[test]
    fn in_front_is_beside_a_speaker_on_its_floor() {
        let speaker = Vec2::new(500.0, 300.0);
        assert!(stands_in_front(Vec2::new(540.0, 310.0), speaker));
        assert!(stands_in_front(Vec2::new(440.0, 300.0), speaker));
        assert!(!stands_in_front(Vec2::new(620.0, 300.0), speaker), "three exhibits along");
        assert!(!stands_in_front(Vec2::new(500.0, 0.0), speaker), "the shelf above");
    }

    /// Every scene parses, has lines, and is spoken only by its speakers.
    #[test]
    fn the_shipped_scenes_are_well_formed() {
        let file: OverheardFile = ron::from_str(include_str!("../assets/data/overheard.ron")).expect("overheard.ron parses");
        for scene in &file.scenes {
            assert!(!scene.lines.is_empty(), "`{}` has no lines", scene.id);
            assert!(scene.pace > 0.0, "`{}` has a pace of {}", scene.id, scene.pace);
            for (speaker, _) in &scene.lines {
                assert!(scene.speakers.contains(speaker), "`{}`: `{speaker}` speaks and is not a speaker", scene.id);
            }
        }
    }

    /// The talk in a room goes on: each scene is heard once, then those that
    /// repeat go round in the order they were heard, each after its wait. A
    /// scene with no `repeat_after` never plays again.
    #[test]
    fn repeating_scenes_go_round_after_each_is_heard() {
        let scene = |id: &str, repeat_after| OverheardScene {
            id: id.into(),
            speakers: Vec::new(),
            earshot: default_earshot(),
            requires: Vec::new(),
            unless: Vec::new(),
            joinable: false,
            pace: default_pace(),
            repeat_after,
            lines: Vec::new(),
        };
        let scenes = [scene("a", Some(60.0)), scene("once", None), scene("b", Some(60.0))];
        let mut heard = Heard::new();
        let mut order = Vec::new();
        // Each scene is 10 s long, and one is asked for each second.
        let mut now = 0.0;
        while now < 200.0 {
            if let Some(index) = next_scene(&scenes, &heard, now, |_| true) {
                order.push((scenes[index].id.as_str(), now));
                now += 10.0;
                heard.insert(scenes[index].id.clone(), now);
            } else {
                now += 1.0;
            }
        }
        assert_eq!(
            order,
            [("a", 0.0), ("once", 10.0), ("b", 20.0), ("a", 70.0), ("b", 90.0), ("a", 140.0), ("b", 160.0)]
        );
        // A visitor's scene that is not heard yet comes before a repeat.
        heard.remove("b");
        assert_eq!(next_scene(&scenes, &heard, 1000.0, |_| true), Some(2));
        assert_eq!(next_scene(&scenes, &heard, 1000.0, |scene| scene.id == "a"), Some(0));
    }
}
