//! Overheard conversations: people nearby talking to each other, which the
//! player hears without stopping to listen.
//!
//! The tier between a bark and a conversation. A bark is one line from one
//! body; a conversation takes control. An overheard scene is an exchange
//! between characters standing near each other, played line by line when the
//! player comes within earshot of every speaker: each line goes in an on-screen
//! box (`VfxMessage::Overheard`) and in a bubble over its speaker, and the
//! player keeps playing. Walk away and the scene stops; come back and it starts
//! again. A scene heard to the end is not played again this session.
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
    line: usize,
    /// Seconds before the next line.
    wait: f32,
}

/// How long a line stays up: long enough to read it.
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
            .add_systems(Update, play_overheard_scenes);
    }
}

/// Start a scene when the player is within earshot of all its speakers, play
/// its lines on their reading time, and stop when the player walks away.
#[allow(clippy::too_many_arguments)]
fn play_overheard_scenes(
    time: Res<Time>,
    scenes: Res<OverheardScenes>,
    mut playback: ResMut<OverheardPlayback>,
    player: Query<
        (&ae::BodyKinematics, Option<&InRoomInstance>),
        ambition_platformer2d_shared_tangle::markers::PrimaryPlayerOnly,
    >,
    bodies: Query<(&CharacterForm, &ae::BodyKinematics, Option<&InRoomInstance>)>,
    conversation: Option<Res<ambition_conversation::ActiveConversation>>,
    cast: ambition_platformer2d::characters::prepared::SessionCast,
    mut vfx: ambition_vfx::vfx::VfxWriter,
) {
    let Some((me, my_room)) = player.iter().next() else {
        return;
    };
    let room = my_room.map(|room| room.0);
    // A conversation the player is in has the floor.
    if conversation.as_deref().is_some_and(|conversation| conversation.is_live()) {
        return;
    }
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
            playback.playing = Some(Playing { scene, line: 0, wait: 0.0 });
        }
    }
    let Some(mut playing) = playback.playing.take() else {
        return;
    };
    playing.wait -= time.delta_secs();
    if playing.wait <= 0.0 {
        let scene = &scenes.0[playing.scene];
        let Some((speaker, words)) = scene.lines.get(playing.line) else {
            playback.heard.insert(scene.id.clone());
            return;
        };
        let seconds = reading_seconds(words);
        let name = cast
            .get()
            .and_then(|cast| cast.get(speaker))
            .map(|character| character.display_name.clone())
            .unwrap_or_else(|| speaker.clone());
        if let Some(kin) = speaker_at(speaker) {
            vfx.write_in(room, ambition_vfx::vfx::VfxMessage::SpeechBubble {
                pos: kin.pos + ae::Vec2::new(0.0, -kin.size().y * 0.72 - 16.0),
                text: words.clone(),
            });
        }
        vfx.write_in(room, ambition_vfx::vfx::VfxMessage::Overheard { speaker: name, text: words.clone(), seconds });
        playing.line += 1;
        playing.wait = seconds;
    }
    playback.playing = Some(playing);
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
