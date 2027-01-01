//! Overheard conversations: people nearby talking to each other, which the
//! player hears without stopping to listen.
//!
//! The tier between a bark and a conversation. A bark is one line from one
//! body; a conversation takes control. An overheard scene is an exchange
//! between characters standing near each other, played line by line when a
//! player comes within earshot of every speaker, each alive. Each line is shown in the
//! caption strip with a portrait and the name of the speaker ([`OverheardView`]),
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
//! The simulation plays the talk of each room and turns its bodies ([`talks`]).
//! This module has the authored scenes (`assets/data/overheard.ron`) and the view:
//! the line that this machine's listener hears, typed out at its own speed. The
//! listener is the body that the first view looks at, so a guest hears the people
//! in its own room ([`listener`]).

use std::collections::BTreeMap;

use ambition_platformer2d::characters::actor::CharacterForm;
use ambition_platformer2d::engine_core as ae;
use ambition_platformer2d::sprite_sheet::character::{social::TALK, Posture};
use ambition_platformer2d::time::{SimStepPeriod, SimTick};
use ambition_platformer2d_interaction::{InteractOperation, InteractSelection};
use ambition_platformer2d_shared_tangle::lifecycle::LiveRooms;
use ambition_platformer2d_shared_tangle::sim_id::SimId;
use ambition_sim_view::local_view::{LocalView, LocalViewId, ResolvedViewSubject};
use ambition_sim_view::talking::TalkingBodies;
use bevy::prelude::*;
use serde::Deserialize;

pub(crate) mod checks;
pub mod talks;

pub use talks::RoomTalks;

/// Where a speaker looks, when the author does not want the default.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub enum Look {
    /// Not at the partner.
    Away,
    /// At this other one: a character, or `@` and the name of a placement.
    At(String),
    Left,
    Right,
}

/// What an author changes for one speaker of a scene. Leave it out, and the body's
/// own posture and place decide.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Staged {
    /// The speaker lies or sleeps on purpose: no warning, and a sleeper talks.
    #[serde(default, deserialize_with = "stated")]
    pub posture: Option<Posture>,
    #[serde(default, deserialize_with = "stated")]
    pub look: Option<Look>,
}

/// `field: Value` for an optional field.
fn stated<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(field: D) -> Result<Option<T>, D::Error> {
    T::deserialize(field).map(Some)
}

/// A short call during a fight. The speaker can keep fighting.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct BattleCall {
    boss: String,
    #[serde(default)]
    delay_s: f32,
    #[serde(default)]
    health: Option<(i32, i32)>,
    #[serde(default)]
    min_hung: usize,
    /// Speak only during the first seconds at a phase's health floor.
    #[serde(default)]
    at_floor_s: Option<f32>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Road {
    trip: String,
    room: String,
    span: (f32, f32),
    #[serde(default)]
    returning: bool,
    /// Only with a guest on the trip (`true`), or only without one (`false`).
    #[serde(default)]
    guest: Option<bool>,
    #[serde(default)]
    boss: Option<(String, bool)>,
    #[serde(default)]
    after: Option<String>,
    #[serde(default)]
    wait_s: f32,
    #[serde(default)]
    battle: Option<BattleCall>,
    #[serde(default)]
    hurt: bool,
    /// On each trip, say one of the lines in place of the full exchange.
    #[serde(default)]
    one_line: bool,
    /// The first speaker jumps once at the start of the line.
    #[serde(default)]
    jump: bool,
}

/// One authored exchange.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OverheardScene {
    /// Names the scene, for the once-per-session memory and the logs.
    pub id: String,
    /// The characters who must all be present, in one room, for it to play. `@name`
    /// is the placement of that name (`NpcSpawn.id`): it tells two bodies of one
    /// character apart.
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
    #[serde(default)]
    pub walks_on: bool,
    #[serde(default)]
    road: Option<Road>,
    /// How quickly the lines follow each other: the time a typed-out line
    /// stays up is divided by this. The typing speed is the player's setting.
    #[serde(default = "default_pace")]
    pub pace: f32,
    /// Seconds after its end when the scene can play again. `None`: once in a
    /// session.
    #[serde(default)]
    pub repeat_after: Option<f32>,
    /// What the author changes for a speaker.
    #[serde(default)]
    pub stage: BTreeMap<String, Staged>,
    /// The speakers call to each other from afar.
    #[serde(default)]
    pub far: bool,
    /// The gesture of a line, by its number from 0: a row name (`shrug`).
    #[serde(default)]
    pub acts: Vec<(usize, String)>,
    /// The listener for a line number, from 0. Use a speaker name or "player".
    #[serde(default)]
    pub to: BTreeMap<usize, String>,
    /// The lines in order: `(speaker, words)`.
    pub lines: Vec<(String, String)>,
}

impl OverheardScene {
    /// The posture that the author states for `speaker`.
    fn posture(&self, speaker: &str) -> Option<Posture> {
        self.stage.get(speaker)?.posture
    }

    fn act(&self, line: usize) -> &str {
        self.acts.iter().find(|(at, _)| *at == line).map_or(TALK, |(_, act)| act)
    }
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

/// Each scene heard to the end, and the tick of its last end.
type Heard = BTreeMap<String, u64>;

/// The scene to start at tick `now`, of those that `can_play`: the first one not
/// heard yet, or else the repeating one that ended the longest ago and has
/// waited its `repeat_after`. Thus each scene is heard before one repeats.
fn next_scene(
    scenes: &[OverheardScene],
    heard: &Heard,
    ledger: Option<&ambition_platformer2d::lives::life::LifeLedger>,
    now: u64,
    ticks: impl Fn(f32) -> u64,
    can_play: impl Fn(usize) -> bool,
) -> Option<usize> {
    scenes
        .iter()
        .enumerate()
        .filter_map(|(index, scene)| match (heard.get(&scene.id).filter(|end| {
            scene.road.as_ref().and_then(|r| ledger?.trip(&r.trip)).is_none_or(|(start, _)| **end >= start)
        }), scene.repeat_after) {
            (None, _) => Some((index, None)),
            (Some(ended), Some(wait)) if now.saturating_sub(*ended) >= ticks(wait) => Some((index, Some(*ended))),
            _ => None,
        })
        .filter(|(index, _)| can_play(*index))
        .min_by_key(|(_, ended)| *ended)
        .map(|(index, _)| index)
}

/// The line and whether Interact selects a speaker who can continue it.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct OverheardView(pub ambition_sim_view::DialogView, pub bool, pub SpeakerCue);

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SpeakerCue {
    /// Size the caption before the first letter appears.
    pub letters: usize,
    pub right: bool,
    pub mark: Option<Entity>,
}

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

/// The overheard talks' part in the rewind and the session.
pub struct OverheardDomain;

impl ambition_platformer2d_core::snapshot::DomainDeclaration for OverheardDomain {
    fn rollback_rows<R: ambition_platformer2d_core::snapshot::RollbackRegistrar>(registrar: &mut R) {
        registrar.rollback_resource_clone_checksum::<RoomTalks>(
            env!("CARGO_PKG_NAME"),
            "content.room_talks",
            "the overheard scene and line of each live room, and when each scene was last heard",
            RoomTalks::probe,
        );
    }

    fn session<S: ambition_platformer2d_core::snapshot::SessionRegistrar>(session: &mut S) {
        session.reset_with_each_session::<RoomTalks>();
    }
}

pub struct OverheardPlugin;

impl Plugin for OverheardPlugin {
    fn build(&self, app: &mut App) {
        use ambition_platformer2d_actor::body::BodyStep;
        use ambition_platformer2d_shared_tangle::schedule::{Platformer2dSimulationPhase, SimScheduleExt as _};
        app.insert_resource(embedded_scenes())
            .init_resource::<RoomTalks>()
            .init_resource::<OverheardView>()
            .add_systems(Update, show_overheard_line);
        ambition_platformer2d::engine::declare_domain_rows::<OverheardDomain>(app);
        ambition_platformer2d_shared_tangle::lifecycle::declare_session::<OverheardDomain>(app);
        ambition_platformer2d_shared_tangle::lifecycle::register_room_write_retractor(
            app, "content.room_talks", talks::retract,
        );
        let sim = app.sim_schedule();
        app.add_systems(
            sim,
            talks::jump_on_cue
                .in_set(ambition_platformer2d_shared_tangle::schedule::ActorDecisionSet::Decide)
                .after(ambition_platformer2d_actor::body::tick_actor_brains),
        );
        app.add_systems(
            sim,
            talks::conduct_room_talks
                .in_set(Platformer2dSimulationPhase::WorldPrep)
                .after(BodyStep::RestStated)
                .before(BodyStep::Attention)
                .before(BodyStep::IdleBarks),
        );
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

/// The line that was shown last: its scene, its number, the tick when it began,
/// and its letters.
type Shown = (usize, usize, u64, usize);

/// Show the line that this machine's listener hears, typed out at the player's
/// own speed. The pause menu hides it, and the simulation holds it.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(crate) fn show_overheard_line(
    mode: Option<Res<State<ambition_platformer2d_shared_tangle::schedule::GameMode>>>,
    (tick, period): (Option<Res<SimTick>>, Option<Res<SimStepPeriod>>),
    (scenes, talks): (Res<OverheardScenes>, Res<RoomTalks>),
    selection: Option<Res<InteractSelection>>,
    history: Option<ResMut<ambition_dialog::RecentDialogue>>,
    voice_catalog: Option<Res<ambition_sfx::voice::DialogueVoiceCatalog>>,
    sound: Option<ambition_sfx::SfxWriter>,
    (mut view, mut talking, names): (ResMut<OverheardView>, ResMut<TalkingBodies>, ambition_characters::control::PlayerNames),
    (views, primary): (
        Query<(&LocalViewId, &ResolvedViewSubject), With<LocalView>>,
        Query<Entity, ambition_platformer2d_shared_tangle::markers::PrimaryPlayerOnly>,
    ),
    bodies: Query<(Entity, &CharacterForm, &ae::BodyKinematics, &SimId)>,
    places: Query<&ae::BodyKinematics>,
    conversation: Option<Res<ambition_conversation::ActiveConversation>>,
    cast: ambition_platformer2d::characters::prepared::SessionCast,
    settings: ambition_platformer2d_world::governing_rules::RulesOf<ambition_dialog::DialogSettings>,
    rooms: LiveRooms,
    mut shown: Local<Option<Shown>>,
) {
    let paused = mode.is_some_and(|mode| *mode.get() == ambition_platformer2d_shared_tangle::schedule::GameMode::Paused);
    let before = shown.take();
    let line = (|| {
        let me = listener(&views, &primary).filter(|_| !paused)?;
        let room = rooms.of(me)?;
        let talk = talks.in_room(room)?;
        let scene = scenes.0.get(talk.scene)?;
        // A conversation of this player has the floor, and its box the top of the
        // screen.
        if conversation.is_some_and(|conversation| conversation.holds(me)) {
            return None;
        }
        // Another player can hear this talk from where this one does not.
        let ear = places.get(me).ok()?.pos;
        let member = |id: &SimId| bodies.iter().find(|(body, _, _, at)| *at == id && rooms.of(*body) == Some(room));
        if !talk.cast.iter().all(|id| member(id).is_some_and(|(_, _, kin, _)| kin.pos.distance(ear) <= scene.earshot * 1.5)) {
            return None;
        }
        let (speaker, words) = &scene.lines[talk.line];
        let addressed = names.address(talk.listener, words);
        let words = addressed.as_ref();
        let place = scene.speakers.iter().position(|name| name == speaker)?;
        let (body, form, kin, _) = member(&talk.cast[place])?;
        let policy = settings.of(me).copied().unwrap_or_default();
        let period = period.map_or(1.0 / 60.0, |period| period.0);
        let elapsed = tick?.0.saturating_sub(talk.began) as f32 * period;
        let text = policy.text_reveal.visible_text(words, elapsed).to_owned();
        let letters = text.chars().count();
        let known = before.filter(|(scene, line, began, _)| (*scene, *line, *began) == (talk.scene, talk.line, talk.began));
        let name = cast
            .get()
            .and_then(|cast| cast.get(form.id()))
            .map(|character| character.display_name.clone())
            .unwrap_or_else(|| form.id().to_owned());
        // A repeat is not new to the history, and would push other talk out of it.
        if let Some(mut history) = history.filter(|_| known.is_none() && !talks.heard(&scene.id)) {
            history.scene_line(
                ambition_input::ParticipantId::PRIMARY.0,
                (talk.began, Some(room.ordinal()), &scene.id, talk.line),
                &name, words,
            );
        }
        let letters_before = known.map_or(0, |(.., letters)| letters);
        talking.letters_shown(body, scene.act(talk.line).to_owned(), letters.saturating_sub(letters_before));
        // A new line, and one that shows at once, has no typing.
        if let Some(mut sfx) = sound.filter(|_| policy.speech_blips && known.is_some() && letters > letters_before) {
            let cue = ambition_dialog::typewriter_blip(
                voice_catalog.as_deref(), form.id(), &scene.id, ambition_dialog::DialogSpeechStyle::Normal,
                words, letters_before, letters,
            );
            if let Some(id) = cue {
                sfx.in_space(Some(ambition_sfx::SfxSpace(room.ordinal())))
                    .write(ambition_sfx::SfxMessage::Play {
                        id,
                        emitter: ambition_sfx::SfxEmitter::point(Vec2::new(kin.pos.x, kin.pos.y)),
                    });
            }
        }
        // The normal Talk operation owns the press, including the first held line.
        let can_join = scene.joinable && selection
            .as_deref()
            .and_then(|selection| selection.of(me))
            .filter(|selected| selected.operation == InteractOperation::Talk)
            .and_then(|selected| bodies.get(selected.target?).ok())
            .is_some_and(|(_, _, _, id)| talk.cast.contains(id));
        *shown = Some((talk.scene, talk.line, talk.began, letters));
        Some(OverheardView(ambition_sim_view::DialogView {
            active: true,
            dialogue_id: scene.id.clone(),
            speaker_character_id: form.id().to_owned(),
            speaker_label: name.clone(),
            conversation_label: name,
            body: text,
            ..Default::default()
        }, can_join, SpeakerCue {
            letters: words.chars().count(),
            right: talk.cast.iter().filter_map(member).filter(|(other, ..)| *other != body)
                .any(|(_, _, other, _)| kin.pos.x > other.pos.x),
            mark: (elapsed < 0.6).then_some(body),
        }))
    })();
    view.set_if_neq(line.unwrap_or_default());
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
            for speaker in scene.stage.keys() {
                assert!(scene.speakers.contains(speaker), "`{}` stages `{speaker}`, who is not a speaker", scene.id);
            }
            for (line, name) in &scene.to {
                assert!(*line < scene.lines.len() && (name == "player" || scene.speakers.contains(name)),
                    "Scene {} has no listener {name} for line {line}.", scene.id);
            }
            for (line, act) in &scene.acts {
                assert!(*line < scene.lines.len(), "`{}` has no line {line} for `{act}`", scene.id);
            }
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
        let scene = |id: &str, repeat_after: Option<f32>| -> OverheardScene {
            ron::from_str(&format!("(id: {id:?}, speakers: [], repeat_after: {repeat_after:?}, lines: [])")).expect("a scene")
        };
        let ticks = |seconds: f32| seconds as u64;
        let scenes = [scene("a", Some(60.0)), scene("once", None), scene("b", Some(60.0))];
        let mut heard = Heard::new();
        let mut order = Vec::new();
        // Each scene is 10 s long, and one is asked for each second (here, a tick).
        let mut now = 0;
        while now < 200 {
            if let Some(index) = next_scene(&scenes, &heard, None, now, ticks, |_| true) {
                order.push((scenes[index].id.as_str(), now));
                now += 10;
                heard.insert(scenes[index].id.clone(), now);
            } else {
                now += 1;
            }
        }
        assert_eq!(
            order,
            [("a", 0), ("once", 10), ("b", 20), ("a", 70), ("b", 90), ("a", 140), ("b", 160)]
        );
        // A visitor's scene that is not heard yet comes before a repeat.
        heard.remove("b");
        assert_eq!(next_scene(&scenes, &heard, None, 1000, ticks, |_| true), Some(2));
        assert_eq!(next_scene(&scenes, &heard, None, 1000, ticks, |scene| scene == 0), Some(0));
    }
}
