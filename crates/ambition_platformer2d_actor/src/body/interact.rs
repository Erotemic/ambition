//! Player → ECS feature interaction (peaceful NPC dialogue, switches).
//!
//! Chests stay in `open_ecs_chests` because they have their own
//! reward/persistence path; this system covers the conversational
//! and switch-activation interactions that share the
//! `PlayerInteractionState` buffered-press contract.
//!
//! Deciding whether the pair has anything to say and what the conversation IS belongs to the
//! dialogue domain, and keeping it here was the last thing pinning `ambition_dialog` into
//! `features`.

// ⭐ NAMED, NOT GLOBBED. This was `use super::*` over the whole
// `features/ecs` module — a channel no `crate::` grep sees. Measured by
// deleting it: bevy's prelude, `ambition_vfx`'s two message types and
// `RoomVisual`, which is `shared_tangle`'s. No monolith vocabulary.
use ambition_characters::actor::{CharacterForm, character_catalog::BarkSituation};
use ambition_characters::prepared::PreparedCharacterRegistry;
use ambition_characters::session_cast::SessionCast;
use ambition_combat::components::{
    ActorDisposition, ActorIdentity, ActorInteraction, CenteredAabb, FeatureName,
};
use ambition_platformer2d_interaction::switches::{SwitchActivated, SwitchFeature};
use ambition_persistence::quest::QuestAdvanceRequested;
use ambition_platformer2d_interaction::{InteractOperation, InteractReach, pose_interact};
use ambition_vfx::vfx::VfxWriter;
use ambition_vfx::vfx::VfxMessage;
use bevy::prelude::*;

// the ONLY dialogue name this module has left, and it is a port rather than a
// type from `ambition_dialog`. See `ambition_conversation::opening`.
use ambition_combat::events::{GameplayBanner, SetFlagsRequested};
#[cfg(feature = "dialogue")]
use ambition_conversation::{DialogueDispatch, npc_talk_dialogue_id};
#[cfg(not(feature = "dialogue"))]
use no_dialogue::{NoDialogue as DialogueDispatch, npc_talk_dialogue_id};

/// What a composition without the dialogue domain answers the three questions
/// the conversation branch asks it: nothing. Short authored replies and
/// switches still work without a dialogue domain.
/// Uninhabited, so only `None` of it exists.
#[cfg(not(feature = "dialogue"))]
mod no_dialogue {
    use bevy::prelude::Entity;

    pub enum NoDialogue {}

    impl NoDialogue {
        pub fn speaker_id(
            &self,
            _body: Entity,
            _interaction: Option<&super::ActorInteraction>,
            _identity: Option<&super::ActorIdentity>,
        ) -> Option<String> {
            match *self {}
        }

        pub fn driving_slot(&self, _body: Entity) -> Option<ambition_characters::control::PlayerSlot> {
            match *self {}
        }

        #[allow(clippy::too_many_arguments)]
        pub fn open_between(
            &mut self,
            _initiator: Entity,
            _talker: Entity,
            _dialogue_id: &str,
            _speaker_name: &str,
            _speaker_id: &str,
            _listener_id: &str,
            _input_owner: ambition_input::InputOwner,
        ) -> bool {
            match *self {}
        }
    }

    pub fn npc_talk_dialogue_id(authored: Option<&str>) -> &str {
        authored.unwrap_or_default()
    }
}
use ambition_platformer2d_shared_tangle::lifecycle::FeatureSimEntity;

pub mod selection;

/// What a talk to this body enters and who it is to: the dialogue node its
/// authored payload names (the generic conversation for none) and the
/// listener's character id (its placement id when it names no character).
fn talk_of<'a>(interaction: &'a ActorInteraction, identity: &'a ActorIdentity) -> (&'a str, &'a str) {
    let interactable = &interaction.interactable;
    let dialogue_id = npc_talk_dialogue_id(match &interactable.kind {
        ambition_interaction::InteractionKind::Npc { dialogue_id, .. } => dialogue_id.as_deref(),
        _ => None,
    });
    (dialogue_id, interactable.character_id().unwrap_or(&identity.id))
}

/// A character can reply without a conversation payload. A placement with
/// an explicit dialogue node keeps that conversation instead of the reply.
/// Use the worn character and the session's cast, not a placement name.
fn interaction_bark<'a>(
    cast: Option<&'a PreparedCharacterRegistry>,
    worn: Option<&CharacterForm>,
    interaction: Option<&ActorInteraction>,
    rotation: u32,
) -> Option<&'a str> {
    if interaction.is_some_and(|interaction| matches!(
        &interaction.interactable.kind,
        ambition_interaction::InteractionKind::Npc { dialogue_id: Some(id), .. }
            if !id.trim().is_empty()
    )) {
        return None;
    }
    cast?.get(worn?.id())?.voice.line(BarkSituation::OnInteract, rotation)
}

/// The seat a conversation opened by a body driven from `slot` belongs to.
/// The `ParticipantId` <-> `PlayerSlot` correspondence lives in one place
/// (`crate::participant_seat`), and that place is this crate.
fn input_owner_of(slot: Option<ambition_characters::control::PlayerSlot>) -> ambition_input::InputOwner {
    slot.map_or(ambition_input::InputOwner::Primary, |slot| {
        ambition_input::InputOwner::Participant(crate::participant_seat::participant_of(slot))
    })
}

/// The bodies Interact can talk to: peaceful feature actors in reach, with
/// an authored short response or a conversation the acting seat can open.
/// The selection ([`selection::select_interactions`]) asks it,
/// and so the prompt, the door and the executors follow it; the conversation part is the dialogue domain's own decision
/// (`ambition_conversation::conversation_entry`), the one the opening asks.
///
/// So a self-conversation with no authored branch, or a body talking to
/// another seat, is not offered, and does not take a door's press.
#[derive(bevy::ecs::system::SystemParam)]
pub struct TalkableBodies<'w, 's> {
    cabins: ambition_platformer2d_world::cabins::CabinAccess<'w, 's>,
    bodies: Query<
        'w,
        's,
        (
            Entity,
            &'static CenteredAabb,
            &'static ActorDisposition,
            Option<&'static ambition_characters::actor::BodyHealth>,
            (
                Has<ambition_combat::death_rules::OutOfPlay>,
                Option<&'static ambition_platformer2d_core::DepthPlane>,
                Has<ambition_combat::components::RequiresFacing>,
                Option<&'static ambition_combat::components::ActorAggression>,
                Option<&'static ambition_platformer2d_world::placements::VoiceOf>,
            ),
            (&'static ActorIdentity, Option<&'static ActorInteraction>, Option<&'static CharacterForm>),
        ),
        (With<FeatureSimEntity>, Or<(With<ActorInteraction>, With<CharacterForm>)>),
    >,
    cast: SessionCast<'w>,
    /// The acting body's own payload and identity, which say who it speaks as.
    speakers: Query<'w, 's, (Option<&'static ActorInteraction>, Option<&'static ActorIdentity>)>,
    // `Option`: a composition without the dialogue domain has no
    // conversation to offer. Authored short replies remain independent.
    #[cfg(feature = "dialogue")]
    conversation: Option<ambition_conversation::ConversationAvailability<'w, 's>>,
    rooms: ambition_platformer2d_shared_tangle::lifecycle::LiveRooms<'w, 's>,
}

impl TalkableBodies<'_, '_> {
    /// The bodies `subject`'s press can talk to now, with their centres. `door`
    /// is the distance to the door it stands in, which keeps the press from a
    /// body no nearer ([`InteractReach::a_door_keeps_the_press`]).
    pub fn talkers(&self, subject: Entity, reach: &InteractReach, door: Option<f32>) -> Vec<(Entity, Vec2)> {
        let speaker = self.speaker(subject);
        self.bodies
            .iter()
            .filter(|(entity, aabb, disposition, health, (out_of_play, plane, requires_facing, aggression, voice), (_, interaction, _))| {
                *entity != subject
                    && reach.can_talk_to(|| self.rooms.of(*entity), aabb, *requires_facing)
                    && ambition_combat::util::talk_refusal(**disposition, *aggression, *health, *out_of_play, *plane, interaction.is_some_and(ActorInteraction::has_a_conversation), *voice).is_none()
                    && !InteractReach::a_door_keeps_the_press(door, aabb.center.distance(reach.pos()))
            })
            .filter(|(entity, .., (identity, interaction, worn))| {
                self.can_answer(subject, *entity, identity, *interaction, *worn, speaker.as_ref())
            })
            .map(|(entity, aabb, ..)| (entity, aabb.center))
            .collect()
    }

    /// Whether this body has an authored short response, for observation.
    pub(crate) fn has_response(&self, entity: Entity) -> bool {
        self.bodies.get(entity).is_ok_and(|(.., (_, interaction, worn))| {
            interaction_bark(self.cast.get(), worn, interaction, 0).is_some()
        })
    }

    /// Whether the body can answer this speaker, before the reach checks.
    pub(crate) fn can_answer_subject(&self, subject: Entity, entity: Entity) -> bool {
        self.bodies.get(entity).is_ok_and(|(.., (identity, interaction, worn))| {
            self.can_answer(subject, entity, identity, interaction, worn, self.speaker(subject).as_ref())
        })
    }

    fn can_answer(
        &self,
        subject: Entity,
        entity: Entity,
        identity: &ActorIdentity,
        interaction: Option<&ActorInteraction>,
        worn: Option<&CharacterForm>,
        speaker: Option<&(String, ambition_input::InputOwner)>,
    ) -> bool {
        if !self.cabins.together(subject, entity) { return false; }
        if interaction_bark(self.cast.get(), worn, interaction, 0).is_some() {
            return true;
        }
        let (Some(interaction), Some((speaker_id, owner))) = (interaction, speaker) else {
            return false;
        };
        let (dialogue_id, listener_id) = talk_of(interaction, identity);
        self.has_conversation(subject, entity, dialogue_id, speaker_id, listener_id, *owner)
    }

    /// The live rooms, for the selection's other targets.
    pub(crate) fn rooms(&self) -> &ambition_platformer2d_shared_tangle::lifecycle::LiveRooms<'_, '_> {
        &self.rooms
    }

    /// Who `subject` speaks as, and the seat its conversation would belong to.
    #[cfg(feature = "dialogue")]
    fn speaker(&self, subject: Entity) -> Option<(String, ambition_input::InputOwner)> {
        let conversation = self.conversation.as_ref()?;
        let (interaction, identity) = self.speakers.get(subject).unwrap_or((None, None));
        let speaker = conversation.speaker_id(subject, interaction, identity)?;
        Some((speaker, input_owner_of(conversation.driving_slot(subject))))
    }

    #[cfg(not(feature = "dialogue"))]
    fn speaker(&self, _subject: Entity) -> Option<(String, ambition_input::InputOwner)> {
        let _ = &self.speakers;
        None
    }

    #[cfg(feature = "dialogue")]
    fn has_conversation(
        &self,
        subject: Entity,
        talker: Entity,
        dialogue_id: &str,
        speaker_id: &str,
        listener_id: &str,
        owner: ambition_input::InputOwner,
    ) -> bool {
        self.conversation
            .as_ref()
            .is_some_and(|conversation| conversation.available(subject, talker, dialogue_id, speaker_id, listener_id, owner).is_ok())
    }

    #[cfg(not(feature = "dialogue"))]
    fn has_conversation(&self, _: Entity, _: Entity, _: &str, _: &str, _: &str, _: ambition_input::InputOwner) -> bool {
        false
    }
}

/// Handle interactions with ECS switches and peaceful NPCs. Chests stay in
/// `open_ecs_chests` because they have their own reward/persistence path.
///
/// The interaction is resolved for the controlled subject — the body the
/// local player is driving (the home avatar during normal play, a possessed
/// actor while possessing). Intent (the buffered `Interact` press) comes from
/// slot-0's input surface, the primary player's `PlayerInteractionState`, which
/// the device writes every frame regardless of which body is possessed; the
/// GEOMETRY (whose AABB decides what's in reach) comes from the driven body. So
/// possessing an actor and pressing Interact activates whatever THAT body is
/// standing next to, not whatever the vacated home avatar is next to. In normal
/// play the two are the same entity, so single-player behavior is unchanged.
pub fn interact_ecs_actors_and_switches(
    // `Option`: a composition that leaves dialogue out (`Capability::Dialogue`)
    // has no conversation authority, and the interaction system still serves
    // switches and short authored replies. No dispatch is the same state as a body with no dialogue
    // identity below: dialogue is skipped, the rest of the system runs.
    #[cfg(feature = "dialogue")] mut dialogue: Option<DialogueDispatch>,
    mut next_mode: ResMut<NextState<ambition_platformer2d_shared_tangle::schedule::GameMode>>,
    mut banner: ResMut<GameplayBanner>,
    // ⭐ EVERY DRIVEN BODY. The gesture half was already per-body —
    // `ActingParticipant` keys the buffered interact off the body's OWN driving
    // slot — and only the subject was singular, so a couch's second seat could
    // stand on a switch and press interact forever.
    driven: ambition_platformer2d_interaction::DrivenBodies,
    // the buffered interact belongs to the SEAT DRIVING THE ACTING BODY,
    // not to slot 0. Under possession those are different controllers, and
    // reading slot 0 meant a possessed body's interaction spent — and was gated
    // by — the home seat's press.
    mut acting: ambition_characters::control::ActingParticipant,
    // The startup-frame fallback subject, and nothing else: the interact POSE is
    // applied to the body that acted, below.
    primary: Query<
        Entity,
        (
            With<ambition_platformer2d_shared_tangle::markers::PlayerEntity>,
            With<ambition_platformer2d_shared_tangle::markers::PrimaryPlayer>,
        ),
    >,
    // Presentation anim for whichever body acted. Body-generic on purpose: a
    // possessed actor plays its own reach-and-open, and the vacated home avatar
    // plays nothing.
    mut anims: Query<&mut ambition_characters::actor::BodyAnimFacts>,
    // The driven body's kinematics — body-generic so the reach test uses the
    // controlled subject's position whether it's the player or a possessed actor.
    // Its frame says which way is forward for the facing gate.
    bodies: Query<(
        &ambition_platformer2d_core::BodyKinematics,
        Option<&ambition_platformer2d_core::SweepSample>,
        Option<&ambition_platformer2d_shared_tangle::frame_env::ResolvedMotionFrame>,
        Option<&ambition_platformer2d_shared_tangle::sim_id::SimId>,
    )>,
    // The driven body's identity + interaction payload, when it has them (a
    // possessed actor). The home avatar has neither and speaks as its worn
    // character instead.
    identities: Query<&ActorIdentity>,
    interactions: Query<&ActorInteraction>,
    // A body can have a full conversation payload or an authored short
    // response from its worn character. Both use the same reach and refusal rules.
    actors: Query<
        (
            Entity,
            &CenteredAabb,
            &ActorDisposition,
            &ActorIdentity,
            Option<&ActorInteraction>,
            Option<&CharacterForm>,
            Option<&ambition_characters::actor::BodyHealth>,
            (
                bevy::prelude::Has<ambition_combat::death_rules::OutOfPlay>,
                Option<&ambition_platformer2d_core::DepthPlane>,
                bevy::prelude::Has<ambition_combat::components::RequiresFacing>,
                Option<&ambition_combat::components::ActorAggression>,
                Option<&ambition_platformer2d_world::placements::VoiceOf>,
            ),
        ),
        (With<FeatureSimEntity>, Or<(With<ActorInteraction>, With<CharacterForm>)>),
    >,
    // ⛔ NO SWITCH STATE HERE. Whether a switch is on is the SAVE's answer, and
    // `drain_switch_activations` performs the toggle; this system only reports
    // the press. Writing a state at press time is wrong for a toggle that has
    // just turned the switch off.
    mut switches: Query<
        (
            Entity,
            &FeatureName,
            &CenteredAabb,
            &SwitchFeature,
            &mut ambition_platformer2d_interaction::ActivationState,
            bevy::prelude::Has<ambition_combat::components::RequiresFacing>,
        ),
        With<FeatureSimEntity>,
    >,
    mut set_flag: MessageWriter<SetFlagsRequested>,
    mut quest_advance: MessageWriter<QuestAdvanceRequested>,
    // With the live rooms and the seats that drive a body, in one parameter:
    // the system is at Bevy's parameter ceiling.
    // The live rooms with their specs: a door the body stands in is nearer
    // than a body to talk to, or not.
    // And the tick, which dates a talk in the talker's room.
    (mut switch_activated, rooms, seats, tick, objects, mut committed, selection, awaited, geometry, cast, props): (
        MessageWriter<SwitchActivated>,
        ambition_platformer2d_world::rooms::LiveRoomSpecs,
        Query<&ambition_characters::control::DrivingParticipant>,
        Option<Res<ambition_time::SimTick>>,
        ambition_platformer2d_shared_tangle::lifecycle::LiveObjects,
        MessageWriter<ambition_platformer2d_interaction::ActivationCommitted>,
        // What each body's press is selected for, at the input cut.
        Option<Res<ambition_platformer2d_interaction::InteractSelection>>,
        // The talks an earlier press waits for, whose sleeper is up now.
        Option<ResMut<ambition_platformer2d_interaction::AwaitedTalks>>,
        // The openings that cut a body: a switch is touched by its admitted
        // material, as the selection had it.
        Option<Res<ambition_platformer2d_shared_tangle::body::geometry::BodyGeometry>>,
        SessionCast,
        Query<(&ambition_platformer2d_interaction::PropTalk, &CenteredAabb,
            Has<ambition_combat::components::RequiresFacing>)>,
    ),
    mut vfx: VfxWriter,
) {
    // How long the player's `Interact` pose holds after the interaction
    // commits. Short enough that the gesture clears before dialogue UI
    // or the room transition takes camera focus.
    const INTERACT_ANIM_HOLD_SECS: f32 = 0.28;
    let live_rooms = rooms.live();
    // The body actually doing the interacting: the controlled subject (the body
    // holding the primary seat), falling back to the primary player itself for
    // the startup frame before the subject resolver has run.
    // ⚠ THE FALLBACK IS THE STARTUP FRAME and nothing else: before a seat is
    // attached there is no driven body at all, and the primary avatar is the
    // subject every single-player fixture expects.
    let mut subjects = driven.entities();
    if subjects.is_empty() {
        subjects.extend(primary.iter().next());
    }
    let mut talk_opened = false;
    let awaited = awaited.filter(|awaited| !awaited.0.is_empty()).map(|mut awaited| std::mem::take(&mut awaited.0)).unwrap_or_default();
    for subject in subjects {
        let awaited = awaited.get(&subject).copied();
        if awaited.is_none() && !acting.buffered_interact(subject) {
            continue;
        }
        let Ok((subject_kin, subject_step, subject_frame, subject_id)) = bodies.get(subject) else {
            continue;
        };
        // A body reaches an NPC or a switch only in its own live room (OW1
        // cut 7b): two live rooms can hold one at the same position.
        let subject_room = live_rooms.of(subject);
        let reach = InteractReach::of(subject_kin, subject_step, subject_frame, subject_room,
            geometry.as_deref().and_then(|geometry| geometry.motion_for(subject, subject_room)));
        // The door this body stands in, if any (`LiveRoomSpecs::nearest_door_under`).
        let door = rooms.nearest_door_under(subject, reach.collision_box(), subject_kin.pos);
        // WHO is doing the talking. A possessed body speaks as the character it IS;
        // the home avatar speaks as the character it WEARS; a body that is neither
        // speaks as its placement. Ids, never display names — a name is a
        // localization artifact and two characters can share one.
        // A gameplay body without an authored identity is not a valid dialogue
        // speaker. Do not silently substitute a process-global default: that
        // would make dialogue authority depend on whichever provider initialized
        // first in this process. A speaker-less body skips dialogue but still
        // works switches below.
        #[cfg(not(feature = "dialogue"))]
        let mut dialogue: Option<DialogueDispatch> = None;
        let speaker_id = dialogue.as_ref().and_then(|dialogue| {
            dialogue.speaker_id(subject, interactions.get(subject).ok(), identities.get(subject).ok(),
            )
        });
        // THE PRESS GOES TO WHAT IT IS SELECTED FOR (interaction I2). The
        // selection (`selection::select_interactions`) ranked what the press
        // reaches at the input cut, with each domain's availability; this
        // executes a Talk or an Activate at its own cut and revalidates the
        // target. A target refused here (another seat opened the
        // conversation since, or the body moved out of reach) leaves the
        // press unspent for the next cut: a higher target that appeared since
        // does not steal it, and no lower one is taken instead.
        let selected = selection.as_deref().and_then(|selection| selection.of(subject));
        let selected_target = |operation: InteractOperation| {
            selected.filter(|selected| selected.operation == operation).and_then(|selected| selected.target)
        };
        // `continue` below leaves the press unspent and goes on to the next
        // body: a body's press is selected for one operation, so nothing else
        // of this body's is to be tried.
        #[cfg(feature = "dialogue")]
        if selected_target(InteractOperation::Talk)
            .filter(|_| !talk_opened)
            .and_then(|entity| props.get(entity).ok().filter(|(_, bounds, facing)|
                reach.touches(live_rooms.of(entity), bounds, *facing)))
            .is_some_and(|(prop, ..)| dialogue.as_mut().is_some_and(|dispatch|
                offer_prop(subject, prop, dispatch, &mut next_mode)))
        {
            acting.consume_interact(subject);
            pose_interact(&mut anims, subject, INTERACT_ANIM_HOLD_SECS);
            talk_opened = true;
            continue;
        }
        #[cfg(not(feature = "dialogue"))]
        let _ = &props;
        if let Some((actor_entity, aabb, disposition, identity, interaction_payload, worn, health, (out_of_play, plane, requires_facing, aggression, voice),
        )) = awaited.or_else(|| selected_target(InteractOperation::Talk)).filter(|_| !talk_opened).and_then(|entity| actors.get(entity).ok())
        {
            // A hostile actor gates dialogue off (an ally fighting beside the
            // player still talks); a dead one is an intangible corpse and
            // cannot be talked to.
            if ambition_combat::util::talk_refusal(*disposition, aggression, health, out_of_play, plane, interaction_payload.is_some_and(ActorInteraction::has_a_conversation), voice).is_some() {
                continue;
            }
            if actor_entity == subject || !reach.can_talk_to(|| live_rooms.of(actor_entity), aabb, requires_facing)
                || InteractReach::a_door_keeps_the_press(door, aabb.center.distance(subject_kin.pos),
                )
            {
                continue;
            }
            // A short reply spends only this press. It does not change mode,
            // hold either body, open Yarn, write quest facts, or play the full
            // conversation's activation effects. The simulation tick selects
            // a line without a new random stream or persistent counter.
            if let Some(line) = interaction_bark(cast.get(), worn, interaction_payload, vfx.tick() as u32) {
                let pos = bodies.get(actor_entity).map_or_else(
                    |_| aabb.center + Vec2::new(0.0, -aabb.size().y * 0.72 - 16.0),
                    |(kin, ..)| crate::body::movement::bark_anchor(kin),
                );
                acting.consume_interact(subject);
                vfx.write_in(live_rooms.of(actor_entity), VfxMessage::SpeechBubble {
                    mood: None,
                    speaker: Some(actor_entity),
                    pos,
                    text: line.to_string(),
                });
                continue;
            }
            let (Some(interaction_payload), Some(speaker_id), Some(dialogue)) =
                (interaction_payload, speaker_id.as_deref(), dialogue.as_mut())
            else {
                continue;
            };
            let interactable = &interaction_payload.interactable;
            let (dialogue_id, listener_id) = talk_of(interaction_payload, identity);

            // THE DIALOGUE DECISION IS THE DIALOGUE DOMAIN'S. Whether this pair
            // has anything to say — a self-conversation needs an authored `__self`
            // branch — and what the conversation IS are both answered there; this
            // system owns the INTERACTION facts (a body, a reach box, a buffered
            // press) and the world-side consequences below.
            //
            // `continue`, not `return`: another body in reach may still be talkable, and the
            // buffered press has not been consumed. An interaction that does not happen must leave
            // no trace — no banner, no flags, no quest pump, no mode flip. WHOSE conversation
            // this is, decided here because the `ParticipantId` ↔ `PlayerSlot` correspondence
            // lives in exactly one place (`crate::participant_seat`) and that place is this crate.
            let input_owner = input_owner_of(dialogue.driving_slot(subject));
            if !dialogue.open_between(
                subject,
                actor_entity,
                dialogue_id,
                &identity.name,
                speaker_id,
                listener_id,
                input_owner,
            ) {
                continue;
            }

            acting.consume_interact(subject);
            pose_interact(&mut anims, subject, INTERACT_ANIM_HOLD_SECS);
            banner.show_in(
                subject_room,
                crate::body::npcs::npc_message(interactable, &identity.name, false),
                2.6,
            );
            // THE DIALOGUE MODE IS FOR ONE PLAYER (OW1 cut 7u, Q163). It is
            // for what is shown (the prompt, the area's title); gameplay goes
            // on in it. A conversation claims only the talker's input
            // (ruling 2026-08-06). So with another seat driving a body, or
            // another room live, the conversation holds only its own
            // participants: the talker's seat is captured by the dialogue
            // input context, and the other participant by its conversation
            // hold.
            let mut driving: Vec<_> = seats.iter().map(|driver| driver.0).collect();
            driving.sort_unstable();
            driving.dedup();
            if live_rooms.count() <= 1 && driving.len() <= 1 {
                ambition_platformer2d_shared_tangle::world_log::note_game_mode_request(
                    ambition_platformer2d_shared_tangle::schedule::GameMode::Dialogue,
                    "npc_interact",
                );
                next_mode.set(ambition_platformer2d_shared_tangle::schedule::GameMode::Dialogue);
            }
            // The talk is the talker's room's act, at this tick: where rooms
            // rewind alone, its flags and the quest step it moves wait for
            // that tick to be confirmed (CW3). What the conversation then
            // grants or sells is the conversation's (the one-conversation
            // coupling, ISL-1b), not this.
            let written = subject_room
                .zip(tick.as_deref())
                .map(|(room, tick)| ambition_platformer2d_shared_tangle::lifecycle::RoomWrite { room, tick: tick.0 });
            let event = ambition_persistence::quest::QuestAdvanceEvent::NpcTalked(identity.id.clone());
            quest_advance.write(QuestAdvanceRequested(event, written.map(|written| (written.room.ordinal(), written.tick))));
            set_flag.write(SetFlagsRequested {
                changes: vec![("met_any_hub_npc".into(), true)],
                reply: None,
                written,
            });
            set_flag.write(SetFlagsRequested {
                changes: vec![(ambition_persistence::save_data::npc_talked_flag(dialogue_id), true)],
                reply: None,
                written,
            });
            vfx.for_room(live_rooms.of(actor_entity)).write(VfxMessage::Cue(ambition_vfx::CueAt::new(ambition_vfx::ParticleCue::Talk, aabb.center)));
            // One conversation is open at a time, so no other body can open one
            // on this tick; another seat's switch press is still served.
            talk_opened = true;
            continue;
        }
        // An awaited talk is not a press: with no talk to open it does nothing.
        if awaited.is_some() {
            continue;
        }
        if let Some(switch_entity) = selected_target(InteractOperation::Activate) {
            let Ok((switch_entity, name, aabb, switch, mut activation_state, requires_facing)) = switches.get_mut(switch_entity) else { continue; };
            let room = live_rooms.of(switch_entity);
            if !reach.touches(room, aabb, requires_facing) {
                continue;
            }
            if let (Some(object), actor, Some(source_room)) = (objects.reference(switch_entity), objects.reference(subject), live_rooms.stamped(switch_entity)) {
                // Native arbitration has selected one reachable target for this press.
                let Some(fact) = activation_state.accept(object, actor, source_room) else { continue; };
                committed.write(fact);
            }
            acting.consume_interact(subject);
            pose_interact(&mut anims, subject, INTERACT_ANIM_HOLD_SECS);
            banner.show_in(room, format!("activated {}", name.0.as_str()), 2.6);
            switch_activated.write(SwitchActivated {
                subject: subject_id.map(|id| ambition_platformer2d_shared_tangle::lifecycle::LiveBodyId::new(id.clone(), subject_room)),
                activation: switch.activation.clone(),
                pos: aabb.center,
                room,
            });
            vfx.for_room(room).write(VfxMessage::Cue(ambition_vfx::CueAt::new(ambition_vfx::ParticleCue::Switch, aabb.center)));
            // ⛔ Switch activation is per-target and PER BODY: this body's turn
            // ends here, and the next body's begins (a `return` here once ended
            // the SYSTEM, so seat a flipping its switch stopped seat b flipping
            // a different one).
        }
    }
}

// Each builds a conversation authority.
#[cfg(feature = "dialogue")]
fn offer_prop(
    subject: Entity,
    prop: &ambition_platformer2d_interaction::PropTalk,
    dialogue: &mut DialogueDispatch,
    next: &mut NextState<ambition_platformer2d_shared_tangle::schedule::GameMode>,
) -> bool {
    let owner = input_owner_of(dialogue.driving_slot(subject));
    if !dialogue.open_prop(subject, &prop.node, &prop.name, owner) {
        return false;
    }
    if dialogue.rooms.count() <= 1 && dialogue.driver.iter().all(|driver| Some(driver.0) == dialogue.driving_slot(subject)) {
        next.set(ambition_platformer2d_shared_tangle::schedule::GameMode::Dialogue);
    }
    true
}

#[cfg(feature = "dialogue")]
pub(super) fn after_rest(
    rested: On<ambition_platformer2d_interaction::Rested>,
    props: Query<&ambition_platformer2d_interaction::PropTalk>,
    mut dialogue: Option<DialogueDispatch>,
    mut next: Option<ResMut<NextState<ambition_platformer2d_shared_tangle::schedule::GameMode>>>,
) {
    if let (Ok(prop), Some(dispatch), Some(next)) =
        (props.get(rested.shrine), dialogue.as_mut(), next.as_deref_mut())
    {
        offer_prop(rested.subject, prop, dispatch, next);
    }
}

#[cfg(all(test, feature = "dialogue"))]
mod tests;

/// What the world does while an authored talk is open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum WorldInTalk {
    /// It stops, where one player in one room talks (`GameMode::Dialogue`).
    Waits,
    /// It goes on: the talk holds only its participants, as a talk does
    /// beside another player.
    GoesOn,
}

/// `actor.talk_to`: the driven body nearest `talker`, in its live room,
/// talks to it, entering the dialogue node `node`. It is the talk an
/// Interact press opens, with the node given (a scene that hands the show to
/// a conversation, or a conversation that goes on after a scene). The
/// conversation is the player's: the box takes that seat's input, and in
/// one room with one seat the game enters the dialogue mode, unless the
/// world goes on around the talk (`actor.talk_alongside`).
pub(crate) fn talk_to(world: &mut World, talker: Entity, node: &str, around: WorldInTalk, requested: Option<Entity>) -> Result<(), String> {
    #[cfg(not(feature = "dialogue"))]
    {
        let _ = (world, talker, node, around, requested);
        Err("this composition has no dialogue".into())
    }
    #[cfg(feature = "dialogue")]
    {
        use bevy::ecs::system::SystemState;
        use ambition_characters::control::DrivingParticipant;
        let mut state: SystemState<(
            DialogueDispatch,
            Query<(Entity, &CenteredAabb, &DrivingParticipant)>,
            Query<(&ActorIdentity, &CenteredAabb, Option<&ActorInteraction>)>,
            Option<ResMut<NextState<ambition_platformer2d_shared_tangle::schedule::GameMode>>>,
        )> = SystemState::new(world);
        let Ok((mut dialogue, drivers, identities, next_mode)) = state.get_mut(world) else {
            return Err("the talk's world cannot be read".into());
        };
        let Ok((identity, talker_box, interaction)) = identities.get(talker) else {
            return Err("the talker has no identity".into());
        };
        if drivers.contains(talker) {
            return Err("a seat drives the talker; talk to a body no seat drives".into());
        }
        // With no dialogue loaded, nothing would present the talk or end it.
        if !dialogue.nodes.contains(node) {
            return Err(format!("no dialogue has a node `{node}`"));
        }
        let room = dialogue.rooms.of(talker);
        let mut seats: Vec<_> = drivers.iter().map(|(_, _, driver)| driver.0).collect();
        seats.sort_unstable();
        seats.dedup();
        let Some((initiator, initiator_box)) = drivers
            .iter()
            .filter(|(body, ..)| requested.is_none_or(|id| id == *body) && dialogue.rooms.of(*body) == room)
            .min_by(|a, b| {
                let far = |aabb: &CenteredAabb| aabb.center.distance_squared(talker_box.center);
                far(a.1).total_cmp(&far(b.1)).then_with(|| a.2 .0.cmp(&b.2 .0))
            })
            .map(|(body, aabb, _)| (body, *aabb))
        else {
            return Err("no seat drives a body in the talker's room".into());
        };
        // It would open and break on the next tick.
        if !ambition_conversation::within_earshot(initiator_box.aabb(), talker_box.aabb()) {
            return Err(format!("the talker is out of earshot ({} px) of the player; walk one to the other first", ambition_conversation::EARSHOT));
        }
        let Some(speaker_id) = dialogue.speaker_id(initiator, None, None) else {
            return Err("the driven body speaks as no character".into());
        };
        let listener_id = interaction
            .and_then(|interaction| interaction.interactable.character_id())
            .unwrap_or(&identity.id)
            .to_owned();
        let input_owner = input_owner_of(dialogue.driving_slot(initiator));
        if !dialogue.open_between(initiator, talker, node, &identity.name, &speaker_id, &listener_id, input_owner) {
            return Err(format!("`{node}` opens no conversation between these two now"));
        }
        dialogue.mark_staged(initiator);
        if around == WorldInTalk::Waits && dialogue.rooms.count() <= 1 && seats.len() <= 1 {
            if let Some(mut next_mode) = next_mode {
                ambition_platformer2d_shared_tangle::world_log::note_game_mode_request(
                    ambition_platformer2d_shared_tangle::schedule::GameMode::Dialogue,
                    "authored_talk",
                );
                next_mode.set(ambition_platformer2d_shared_tangle::schedule::GameMode::Dialogue);
            }
        }
        state.apply(world);
        Ok(())
    }
}

/// Address one participant. A closer bystander cannot take this conversation.
pub fn address(world: &mut World, talker: Entity, listener: Entity, node: &str) -> Result<(), String> {
    talk_to(world, talker, node, WorldInTalk::Waits, Some(listener))
}
