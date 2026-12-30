//! Which bodies are seen to speak now.
//!
//! Presentation only, on this machine's clock: the text of a line types out at
//! the player's own speed, and the mouth follows the text. Each kind of talk says
//! who speaks ([`TalkingBodies::speak`]): a dialogue box here, a speech bubble in
//! the renderer, an overheard scene in the game that plays it.

use std::borrow::Cow;
use std::collections::HashMap;

use bevy::prelude::*;

/// A body that speaks now.
#[derive(Clone, Debug, PartialEq)]
pub struct TalkPose {
    /// The gesture, by the name of its standing row (`talk`, `shrug`).
    pub act: Cow<'static, str>,
    /// Seconds since it began to speak: the clock of the row.
    pub elapsed: f32,
    left: f32,
}

/// See the module doc.
#[derive(Resource, Clone, Debug, Default)]
pub struct TalkingBodies(HashMap<Entity, TalkPose>);

/// How long a mouth goes on after the last letter.
const AFTER_THE_LAST_LETTER_S: f32 = 0.3;
/// How fast text that shows at once is spoken, and the longest that one lasts.
const LETTERS_PER_SECOND: f32 = 45.0;
const LONGEST_S: f32 = 2.0;

impl TalkingBodies {
    /// `body` speaks for `seconds` from now. A body that speaks already goes on.
    pub fn speak(&mut self, body: Entity, act: impl Into<Cow<'static, str>>, seconds: f32) {
        let act = act.into();
        let pose = self.0.entry(body).or_insert_with(|| TalkPose { act: act.clone(), elapsed: 0.0, left: 0.0 });
        if pose.act != act {
            *pose = TalkPose { act, elapsed: 0.0, left: 0.0 };
        }
        pose.left = pose.left.max(seconds);
    }

    /// `letters` more of the line of `body` came into view.
    pub fn letters_shown(&mut self, body: Entity, act: impl Into<Cow<'static, str>>, letters: usize) {
        if letters > 0 {
            self.speak(body, act, (letters as f32 / LETTERS_PER_SECOND).clamp(AFTER_THE_LAST_LETTER_S, LONGEST_S));
        }
    }

    /// `body` says all of `text` at once, in a speech bubble.
    pub fn says(&mut self, body: Entity, text: &str) {
        self.speak(body, ambition_sprite_sheet::character::social::TALK, (0.4 + 0.055 * text.chars().count() as f32).min(LONGEST_S));
    }

    /// `body` closes its mouth now.
    pub fn stop(&mut self, body: Entity) {
        self.0.remove(&body);
    }

    pub fn pose(&self, body: Entity) -> Option<&TalkPose> {
        self.0.get(&body)
    }
}

/// Run the clock of each body that speaks.
pub(crate) fn advance_talking_bodies(time: Option<Res<Time>>, mut talking: ResMut<TalkingBodies>) {
    if talking.0.is_empty() {
        return;
    }
    let dt = time.map_or(0.0, |time| time.delta_secs());
    talking.0.retain(|_, pose| {
        pose.elapsed += dt;
        pose.left -= dt;
        pose.left > 0.0
    });
}

/// The body whose line a dialogue box types out speaks. The others listen.
#[cfg(feature = "dialogue")]
pub(crate) fn speakers_of_the_boxes_talk(
    view: Res<crate::DialogView>,
    slots: Query<(Entity, &crate::SlotDialogView)>,
    conversation: Option<Res<ambition_conversation::ActiveConversation>>,
    scenes: Option<Res<ambition_platformer2d_shared_tangle::lifecycle::ScenePresentation>>,
    forms: Query<(Entity, &ambition_characters::actor::CharacterForm)>,
    rooms: ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
    mut talking: ResMut<TalkingBodies>,
    // The letters that each box showed last.
    mut shown: Local<HashMap<Option<Entity>, usize>>,
) {
    let boxes = std::iter::once((None, &*view)).chain(slots.iter().map(|(slot, view)| (Some(slot), &view.0)));
    let mut now = HashMap::new();
    for (key, view) in boxes.filter(|(_, view)| view.active) {
        let letters = view.body.chars().count();
        now.insert(key, letters);
        // A new line starts again from its first letter.
        let before = shown.get(&key).copied().filter(|before| *before <= letters).unwrap_or(0);
        if letters == before {
            continue;
        }
        let is_speaker = |body: Entity| forms.get(body).is_ok_and(|(_, form)| form.id() == view.speaker_character_id);
        let speaker = match view.instance.as_ref() {
            Some(instance) => conversation.as_deref().and_then(|live| live.of_instance(instance)).and_then(|live| {
                live.talker.into_iter().chain(live.bodies()).find(|body| is_speaker(*body))
            }),
            None => {
                let room = scenes.as_deref()
                    .and_then(|scenes| scenes.lines.iter().find(|line| line.script_id == view.dialogue_id))
                    .and_then(|line| line.room);
                forms.iter().map(|(body, _)| body).filter(|body| is_speaker(*body))
                    .filter(|body| room.is_none_or(|room| rooms.of(*body).is_some_and(|at| at.ordinal() == room)))
                    .min()
            }
        };
        if let Some(speaker) = speaker {
            talking.letters_shown(speaker, ambition_sprite_sheet::character::social::TALK, letters - before);
        }
    }
    *shown = now;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A mouth moves while the letters come, stops soon after the last one, and
    /// does not begin its row again with each letter.
    #[test]
    fn a_mouth_follows_the_letters() {
        let mut app = App::new();
        app.init_resource::<TalkingBodies>().init_resource::<Time>().add_systems(Update, advance_talking_bodies);
        let body = app.world_mut().spawn_empty().id();
        let tick = |app: &mut App| {
            app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_millis(100));
            app.update();
        };
        for _ in 0..10 {
            app.world_mut().resource_mut::<TalkingBodies>().letters_shown(body, "talk", 4);
            tick(&mut app);
        }
        let elapsed = app.world().resource::<TalkingBodies>().pose(body).expect("it speaks").elapsed;
        assert!((elapsed - 1.0).abs() < 0.01, "one clock for the line: {elapsed}");
        for _ in 0..4 {
            tick(&mut app);
        }
        assert!(app.world().resource::<TalkingBodies>().pose(body).is_none());
    }
}

/// Read the current disposition when a body starts a line. An attack can
/// change the disposition of a peaceful speaker.
#[derive(bevy::ecs::system::SystemParam)]
pub struct BarkSpeakers<'w, 's> {
    bodies: Query<'w, 's, (
        Option<&'static ambition_characters::actor::CharacterForm>,
        Option<&'static ambition_combat::components::ActorDisposition>,
    )>,
    cast: Option<Res<'w, ambition_characters::actor::character_catalog::CharacterCatalog>>,
}

impl BarkSpeakers<'_, '_> {
    pub fn mood(&self, body: Entity, text: &str) -> ambition_entity_catalog::BarkMood {
        use ambition_entity_catalog::BarkMood;
        let Ok((form, disposition)) = self.bodies.get(body) else { return BarkMood::Plain };
        if let Some(mood) = form.and_then(|form| self.cast.as_ref()?.get(form.id())?.barks.mood) {
            return mood;
        }
        if disposition.is_some_and(|d| d.is_hostile()) && text.trim_end().ends_with('!') {
            BarkMood::Shout
        } else {
            BarkMood::Plain
        }
    }
}
