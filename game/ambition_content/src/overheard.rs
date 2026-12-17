//! Overheard conversations: people nearby talking to each other, which the
//! player hears without stopping to listen.
//!
//! The tier between a bark and a conversation. A bark is one line from one
//! body; a conversation takes control. An overheard scene is an exchange
//! between characters standing near each other, played line by line when the
//! player comes within earshot of every speaker. Each line is shown in the
//! dialogue box itself (portrait, name, typed-out words: [`OverheardView`]),
//! with no input hint and no hold, and the player keeps playing. Walk away and
//! the scene stops; come back and it starts again. A scene heard to the end is
//! not played again this session.
//!
//! The scenes are authored in `assets/data/overheard.ron`. Presentation only:
//! nothing here is simulation state, holds a body, or writes a flag.

use ambition_platformer2d::characters::actor::CharacterForm;
use ambition_platformer2d::engine_core as ae;
use ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance;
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
    /// The lines in order: `(speaker character id, words)`.
    pub lines: Vec<(String, String)>,
}

fn default_earshot() -> f32 {
    300.0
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
    heard: std::collections::BTreeSet<String>,
    playing: Option<Playing>,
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

/// The overheard line in the dialogue box, drawn by the game's dialogue
/// presenter: `active` while a line is up. It has no input owner, no choices
/// and no confirm, so the box asks nothing of the player.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct OverheardView(pub ambition_sim_view::DialogView);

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
/// away or a conversation opens.
#[allow(clippy::too_many_arguments)]
fn play_overheard_scenes(
    time: Res<Time>,
    scenes: Res<OverheardScenes>,
    mut playback: ResMut<OverheardPlayback>,
    mut view: ResMut<OverheardView>,
    player: Query<
        (Entity, &ae::BodyKinematics, Option<&InRoomInstance>),
        ambition_platformer2d_shared_tangle::markers::PrimaryPlayerOnly,
    >,
    bodies: Query<(&CharacterForm, &ae::BodyKinematics, Option<&InRoomInstance>)>,
    conversation: Option<Res<ambition_conversation::ActiveConversation>>,
    cast: ambition_platformer2d::characters::prepared::SessionCast,
    settings: ambition_platformer2d_world::governing_rules::RulesOf<ambition_dialog::DialogSettings>,
) {
    let shown = show_overheard_line(&time, &scenes, &mut playback, &player, &bodies, conversation.as_deref(), &cast, &settings);
    let shown = shown.unwrap_or_default();
    if view.0 != shown {
        view.0 = shown;
    }
}

/// Advance the scene playing, and the line it shows now.
#[allow(clippy::too_many_arguments)]
fn show_overheard_line(
    time: &Time,
    scenes: &OverheardScenes,
    playback: &mut OverheardPlayback,
    player: &Query<
        (Entity, &ae::BodyKinematics, Option<&InRoomInstance>),
        ambition_platformer2d_shared_tangle::markers::PrimaryPlayerOnly,
    >,
    bodies: &Query<(&CharacterForm, &ae::BodyKinematics, Option<&InRoomInstance>)>,
    conversation: Option<&ambition_conversation::ActiveConversation>,
    cast: &ambition_platformer2d::characters::prepared::SessionCast,
    settings: &ambition_platformer2d_world::governing_rules::RulesOf<ambition_dialog::DialogSettings>,
) -> Option<ambition_sim_view::DialogView> {
    let (player_entity, me, my_room) = player.iter().next()?;
    let room = my_room.map(|room| room.0);
    // A conversation the player is in has the floor, and its box the top of
    // the screen.
    if conversation.is_some_and(|conversation| conversation.is_live()) {
        playback.playing = None;
        return None;
    }
    let reveal = settings.of(player_entity).copied().unwrap_or_default().text_reveal;
    let speaker_at = |id: &str| {
        bodies
            .iter()
            .filter(|(form, _, body_room)| form.id() == id && body_room.map(|r| r.0) == room)
            .map(|(_, kin, _)| *kin)
            .min_by(|a, b| a.pos.distance(me.pos).total_cmp(&b.pos.distance(me.pos)))
    };
    let within = |scene: &OverheardScene, reach: f32| {
        scene
            .speakers
            .iter()
            .all(|id| speaker_at(id).is_some_and(|kin| kin.pos.distance(me.pos) <= reach))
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
        let next = scenes
            .0
            .iter()
            .position(|scene| !playback.heard.contains(&scene.id) && !scene.lines.is_empty() && within(scene, scene.earshot));
        if let Some(scene) = next {
            playback.playing = Some(Playing { scene, line: None, elapsed: 0.0, seconds: 0.0 });
        }
    }
    let mut playing = playback.playing.take()?;
    let scene = &scenes.0[playing.scene];
    playing.elapsed += time.delta_secs();
    if playing.line.is_none() || playing.elapsed >= playing.seconds {
        let next = playing.line.map_or(0, |line| line + 1);
        let Some((_, words)) = scene.lines.get(next) else {
            playback.heard.insert(scene.id.clone());
            return None;
        };
        playing.line = Some(next);
        playing.elapsed = 0.0;
        playing.seconds = reveal.duration(words) + reading_seconds(words);
    }
    let (speaker, words) = &scene.lines[playing.line.expect("a line is shown")];
    let name = cast
        .get()
        .and_then(|cast| cast.get(speaker))
        .map(|character| character.display_name.clone())
        .unwrap_or_else(|| speaker.clone());
    let body = reveal.visible_text(words, playing.elapsed).to_owned();
    playback.playing = Some(playing);
    Some(ambition_sim_view::DialogView {
        active: true,
        dialogue_id: scene.id.clone(),
        speaker_character_id: speaker.clone(),
        speaker_label: name.clone(),
        conversation_label: name,
        body,
        ..Default::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every scene parses, has lines, and is spoken only by its speakers.
    #[test]
    fn the_shipped_scenes_are_well_formed() {
        let file: OverheardFile = ron::from_str(include_str!("../assets/data/overheard.ron")).expect("overheard.ron parses");
        for scene in &file.scenes {
            assert!(!scene.lines.is_empty(), "`{}` has no lines", scene.id);
            for (speaker, _) in &scene.lines {
                assert!(scene.speakers.contains(speaker), "`{}`: `{speaker}` speaks and is not a speaker", scene.id);
            }
        }
    }
}
