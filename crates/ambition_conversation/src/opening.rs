//! Deciding that a conversation happens, and opening it.
//!
//! The half of "somebody pressed Interact next to an NPC" that is about
//! DIALOGUE rather than about interaction: who is speaking, who is being spoken
//! to, whether the pair has anything to say, and which seat owns the box.
//!
use bevy::prelude::*;

use ambition_combat::components::{ActorIdentity, ActorInteraction};

use super::authority::{ActiveConversation, LiveConversation};
use ambition_input::InputOwner;
use super::instance::ConversationInstanceId;

/// The dialogue-dispatch seam: everything the interaction system needs to decide
/// WHETHER a conversation happens and WHO it is between.
///
/// Grouped into one `SystemParam` because they are one concern, and because the
/// interact system is already at Bevy's parameter ceiling — a signal that a
/// system reaching for this many worlds should name its sub-worlds.
#[derive(bevy::ecs::system::SystemParam)]
pub struct DialogueDispatch<'w, 's> {
    /// What the SIMULATION believes about the live conversation. Rollback-owned.
    ///
    /// Reading it would branch on another timeline's state; writing it (which this did, to open the
    /// runner) replays the write. The box follows this resource now and nothing here names it.
    pub conversation: ResMut<'w, ActiveConversation>,
    /// WHEN a conversation opened, which is part of what it IS — see
    /// [`LiveConversation::instance`]. `Option` for the same reason preparation's
    /// is: a composition with no timeline has no replay to disagree with.
    pub tick: Option<Res<'w, ambition_time::SimTick>>,
    /// Who drives a body, for attributing the conversation to a seat.
    ///
    /// `DrivingParticipant` is what answers "whose body is this" — possession is
    /// a SEAT REDIRECT, so a possessed actor's conversation belongs to the seat
    /// that possessed it without this needing to know possession exists.
    pub driver: Query<'w, 's, &'static ambition_characters::control::DrivingParticipant>,
    /// Which Yarn nodes content compiled. Read to decide whether a
    /// self-conversation has a branch to enter; an unpopulated index never
    /// suppresses.
    pub nodes: Res<'w, ambition_dialog::DialogueNodeIndex>,
    /// The two bodies' STABLE identities, for the conversation's instance id.
    ///
    /// not the entities beside them: GGRS remaps entity handles on
    /// `LoadWorld`, so an id built from one names a different body after a
    /// restore. A body with no `SimId` yields `None`, which is a weaker id
    /// rather than a wrong one — see [`ConversationInstanceId`].
    pub sim_ids: Query<'w, 's, &'static ambition_platformer2d_shared_tangle::sim_id::SimId>,
    /// The live room the initiator opens in, for the instance id: two live
    /// instances of one room can hold equal `SimId`s.
    pub rooms: ambition_platformer2d_shared_tangle::lifecycle::LiveRooms<'w, 's>,
    /// The character a speaking body is WEARING — read from the ENTITY's
    /// canonical `CharacterForm` identity, not the app-local startup selection
    /// resource, so after a runtime re-wear or snapshot restore the home avatar
    /// speaks as the character it currently IS.
    pub worn: Query<'w, 's, &'static ambition_characters::actor::CharacterForm>,
}

impl DialogueDispatch<'_, '_> {
    /// The id that answers "who is this body?" for dialogue purposes, for a body
    /// that is about to speak.
    ///
    /// A gameplay body without an authored identity is not a valid dialogue
    /// speaker, and the answer is `None` rather than a process-global default:
    /// substituting one would make dialogue authority depend on whichever
    /// provider initialized first in this process.
    pub fn speaker_id(
        &self,
        body: Entity,
        interaction: Option<&ActorInteraction>,
        identity: Option<&ActorIdentity>,
    ) -> Option<String> {
        dialogue_identity(interaction, identity)
            .or_else(|| self.worn.get(body).ok().map(|worn| worn.id().to_string()))
    }

    /// Decide whether this pair has a conversation, and open it if they do.
    ///
    /// Returns `false` when there is nothing to say — a self-conversation with
    /// no authored `__self` branch — so the caller can leave the interaction
    /// with no trace: no banner, no flags, no quest pump, no mode flip.
    ///
    /// AND THE TEXT BOX IS NOT OPENED FROM HERE. The caller runs in the
    /// SIM schedule, so a rollback across the tick somebody pressed Interact
    /// replays it — and `DialogState::start` is not a harmless setter: it resets
    /// the line, the options and the typewriter and enqueues a
    /// `runner.start_node`. `DialogState` is left out of rollback so a rewind
    /// does not stutter the box, and replaying that call stuttered it anyway.
    /// The box is a PROJECTION of the authority now, so everything it needs is
    /// stated here, at the tick the decision is made.
    ///
    /// the whole value in one call, and both bodies symmetrically: a
    /// conversation the world keeps running through has to be able to ask about
    /// both — how far apart they are, whether either can hold station, whether
    /// either was hit — and none of that can be asked of a character id.
    pub fn open_between(
        &mut self,
        initiator: Entity,
        talker: Entity,
        dialogue_id: &str,
        speaker_name: &str,
        speaker_id: &str,
        listener_id: &str,
        input_owner: InputOwner,
    ) -> bool {
        let context = ambition_dialog::DialogueContext::between(speaker_id, listener_id);
        let Ok(entry_node) =
            conversation_entry(&self.conversation, &self.nodes, initiator, talker, dialogue_id, &context, input_owner)
        else {
            return false;
        };
        self.open(initiator, Some(talker), entry_node, speaker_name, input_owner, context);
        true
    }

    /// A prop has a display name and a dialogue node. Only the initiator has a body.
    pub fn open_prop(
        &mut self, initiator: Entity, node: &str, name: &str, input_owner: InputOwner,
    ) -> bool {
        if self.conversation.of_body(initiator).is_some() || !self.nodes.contains(node) {
            return false;
        }
        let Some(speaker) = self.speaker_id(initiator, None, None) else { return false };
        self.open(initiator, None, node.to_owned(), name, input_owner,
            ambition_dialog::DialogueContext::between(speaker, ""));
        true
    }

    fn open(
        &mut self, initiator: Entity, talker: Option<Entity>, entry_node: String,
        speaker_name: &str, input_owner: InputOwner, context: ambition_dialog::DialogueContext,
    ) {
        self.conversation.open(LiveConversation {
            // WHICH conversation this is: when it opened, which node, which two
            // bodies, and what Yarn is entered with — every ingredient read off
            // the world at this tick, so a resimulation of it mints an equal id
            // and a narrative record from the original run still finds its own
            // conversation.
            // `SimId`, never these entities: `LoadWorld` remaps handles.
            // and the CONTEXT, not just the bodies. `speaker_id` above
            // falls back to the initiator's `CharacterForm`, which is
            // rollback-owned: two corrected timelines can agree on the tick, the
            // node and both `SimId`s while entering Yarn as different characters.
            instance: ConversationInstanceId::mint_in_room(
                self.rooms.of(initiator).map(|room| room.ordinal()),
                self.tick.as_ref().map_or(0, |tick| tick.0),
                entry_node,
                self.sim_ids.get(initiator).ok().cloned(),
                talker.and_then(|body| self.sim_ids.get(body).ok()).cloned(),
                &context,
            ),
            initiator: Some(initiator),
            talker,
            voice: None,
            joined: Vec::new(),
            staged: false,
            input_owner,
            speaker_name: speaker_name.to_owned(),
        });
    }

    /// The conversation just opened by `initiator` was opened by a scene or a
    /// script: see [`LiveConversation::staged`].
    pub fn mark_staged(&mut self, initiator: Entity) {
        for live in self.conversation.conversations_mut().filter(|live| live.initiator == Some(initiator)) {
            live.staged = true;
        }
    }

    /// Which seat is DRIVING this body, for the caller to attribute the
    /// conversation with.
    ///
    /// `DrivingParticipant` is what actually answers "whose body is this" —
    /// a seat that possessed an actor and walked it up to an NPC is the answer
    /// here without this knowing possession exists.
    ///
    /// What moved is the dependency: attributing a conversation never required knowing how "who
    /// drives" is spelled. The component lives in `ambition_characters::brain`, so this costs no
    /// new crate edge.
    ///
    /// it returns the SLOT, and the conversion to a participant is the
    /// caller's. `ParticipantId` and `PlayerSlot` are two concepts sharing one
    /// number, and `crate::participant_seat` is the ONE place that correspondence
    /// lives — precisely because `ambition_input` and `ambition_characters` are
    /// siblings that cannot see each other. Converting here would make this
    /// module a second owner of it, and would put a `participant_seat` edge into
    /// a module whose whole carve accounting is two edges to the BARK.
    pub fn driving_slot(&self, body: Entity) -> Option<ambition_characters::control::PlayerSlot> {
        self.driver.get(body).ok().map(|driver| driver.0)
    }
}

/// Why a pair has no conversation to open now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConversationRefusal {
    /// One of the two bodies is talking to another seat, and is not taken
    /// from it.
    HeldByAnotherSeat,
    /// The speaker is the listener and content authored nothing for a body
    /// to say to itself.
    NothingToSayToItself,
}

/// THE CONVERSATION DECISION: does this pair have a conversation the seat
/// `input_owner` can open, and which node does it enter? Effect-free, so the
/// interaction's selection (and the prompt it feeds), a door deciding
/// whether a press is its own, and the opening itself ask the one rule.
///
/// - Each seat talks in its own conversation, on its own runner and in its
///   own box (SIMULATION-ISLANDS N1-N3). A body already talking to another
///   seat is not taken from it; the seat's own talk is replaced.
/// - SELF-TALK. The speaker IS the listener: the player possessed this
///   body, or wears the character it is. By default a body has nothing to
///   say to itself; content opts in by authoring a `<dialogue_id>__self`
///   node, which becomes the node entered.
pub fn conversation_entry(
    conversation: &ActiveConversation,
    nodes: &ambition_dialog::DialogueNodeIndex,
    initiator: Entity,
    talker: Entity,
    dialogue_id: &str,
    context: &ambition_dialog::DialogueContext,
    input_owner: InputOwner,
) -> Result<String, ConversationRefusal> {
    if conversation.held_by_another_seat(input_owner, &[initiator, talker]) {
        return Err(ConversationRefusal::HeldByAnotherSeat);
    }
    nodes.entry_node(dialogue_id, context.speaker_is_self).ok_or(ConversationRefusal::NothingToSayToItself)
}

/// The conversation decision read without opening anything: what the
/// interaction's selection and a door ask ([`conversation_entry`]), beside
/// [`DialogueDispatch`], which opens. Read-only, so a system that only
/// decides can hold it alongside other readers.
#[derive(bevy::ecs::system::SystemParam)]
pub struct ConversationAvailability<'w, 's> {
    conversation: Res<'w, ActiveConversation>,
    nodes: Res<'w, ambition_dialog::DialogueNodeIndex>,
    worn: Query<'w, 's, &'static ambition_characters::actor::CharacterForm>,
    driver: Query<'w, 's, &'static ambition_characters::control::DrivingParticipant>,
}

impl ConversationAvailability<'_, '_> {
    /// The id `body` speaks as ([`DialogueDispatch::speaker_id`]'s rule).
    pub fn speaker_id(&self, body: Entity, interaction: Option<&ActorInteraction>, identity: Option<&ActorIdentity>) -> Option<String> {
        dialogue_identity(interaction, identity).or_else(|| self.worn.get(body).ok().map(|worn| worn.id().to_string()))
    }

    /// Which seat drives `body` ([`DialogueDispatch::driving_slot`]).
    pub fn driving_slot(&self, body: Entity) -> Option<ambition_characters::control::PlayerSlot> {
        self.driver.get(body).ok().map(|driver| driver.0)
    }

    /// Does `initiator`, speaking as `speaker_id`, have a conversation with
    /// `talker` (as `listener_id`, entering `dialogue_id`) that the seat
    /// `input_owner` can open now?
    pub fn available(
        &self,
        initiator: Entity,
        talker: Entity,
        dialogue_id: &str,
        speaker_id: &str,
        listener_id: &str,
        input_owner: InputOwner,
    ) -> Result<String, ConversationRefusal> {
        let context = ambition_dialog::DialogueContext::between(speaker_id, listener_id);
        conversation_entry(&self.conversation, &self.nodes, initiator, talker, dialogue_id, &context, input_owner)
    }
}

/// Select the entry node for an NPC talk. An absent or blank authored ID
/// selects the generic conversation. Runtime and content validation use this
/// rule so that their dialogue IDs agree.
pub fn npc_talk_dialogue_id(authored: Option<&str>) -> &str {
    match authored {
        Some(dialogue_id) if !dialogue_id.trim().is_empty() => dialogue_id,
        _ => "generic_npc",
    }
}

/// The id that answers "who is this body?" for dialogue purposes.
///
/// CHARACTER identity wins over PLACEMENT identity. A character id names a
/// person; a placement id names a spot on a map. `$speaker_is_self` is only a
/// useful signal under the first reading: it must fire when you walk up to the
/// Hall pedestal of the character you are wearing, not merely when a body
/// somehow interacts with its own placement.
///
/// Returns `None` for a body with neither — the home avatar, whose identity is
/// the character it wears.
fn dialogue_identity(
    interaction: Option<&ActorInteraction>,
    identity: Option<&ActorIdentity>,
) -> Option<String> {
    if let Some(character_id) = interaction.and_then(|i| i.interactable.character_id()) {
        return Some(character_id.to_string());
    }
    identity.map(|identity| identity.id.clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambition_platformer2d_core as ae;

    #[test]
    fn a_blank_dialogue_id_means_absent_not_a_yarn_node_named_nothing() {
        for authored in [None, Some(""), Some("   ")] {
            assert_eq!(npc_talk_dialogue_id(authored), "generic_npc");
        }
        assert_eq!(npc_talk_dialogue_id(Some("hub_guide")), "hub_guide");
        assert_eq!(npc_talk_dialogue_id(Some(" authored ")), " authored ");
    }

    /// CHARACTER identity beats PLACEMENT identity, and `$speaker_is_self`
    /// is why: it must fire when you walk up to the Hall pedestal of the
    /// character you are wearing, not merely when a body interacts with its own
    /// placement.
    #[test]
    fn character_identity_beats_placement_identity() {
        let interactable = ambition_interaction::Interactable::new(
            "some_ldtk_placement_iid",
            "Talk",
            ae::Aabb::new(ae::Vec2::ZERO, ae::Vec2::new(24.0, 40.0)),
            ambition_interaction::InteractionKind::Npc {
                character_id: Some("player_robot_v3".into()),
                dialogue_id: Some("hall_player".into()),
                patrol_radius: 0.0,
                patrol_path_id: None,
                brain_override: None,
            },
        );
        let interaction = ActorInteraction {
            interactable,
        };
        let identity = ActorIdentity::new("some_ldtk_placement_iid", "Player");
        assert_eq!(
            dialogue_identity(Some(&interaction), Some(&identity)).as_deref(),
            Some("player_robot_v3"),
        );
        // A body with no character identity falls back to its placement.
        assert_eq!(
            dialogue_identity(None, Some(&identity)).as_deref(),
            Some("some_ldtk_placement_iid"),
        );
        // The home avatar has neither; the caller supplies its worn character.
        assert_eq!(dialogue_identity(None, None), None);
    }
}
