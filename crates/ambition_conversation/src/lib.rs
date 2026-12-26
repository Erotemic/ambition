//! Conversation continuity and rollback authority.
//!
//! [`ActiveConversation`] is the simulation authority for a live conversation.
//! Holds, UI state, and other presentation are projections rebuilt from it.
//! Gameplay-bearing narrative outputs cross back through the narrative-input
//! ledger with the conversation identity and simulation tick attached.
//!
//! This crate does not derive the `ParticipantId`/player-slot correspondence; the
//! caller supplies [`ambition_input::InputOwner`]. Payload vocabulary remains owned by
//! the domain that consumes it, while [`ConversationPlugin`] owns conversation
//! registration and ordering.
//!
//! ⛔⛔ WHAT THIS CRATE REFUSES.
//!
//! - **Presentation.** A live conversation's UI, reveal timing and overlay are
//!   projections rebuilt FROM [`ActiveConversation`], and they belong to
//!   `ambition_dialog` — which this crate depends on and which declares itself
//!   content-free for the same reason.
//! - **Named content.** No line of dialogue, no speaker, no barks table. Banter
//!   arrived here as the RULE for when characters may talk over each other; the
//!   words are a game content crate's.
//! - **Who is speaking to whom.** The caller supplies
//!   [`ambition_input::InputOwner`]; deriving it from a player slot here would make
//!   this crate reason about seats it cannot see.

mod authority;
// Session/UI glue that projects the conversation authority into `ambition_dialog`.
#[cfg(feature = "ui")]
pub mod dialog;
mod hold;
mod instance;
mod ledger;
mod membership;
mod music;
mod opening;
mod plugin;
mod rooms;
mod rules;
mod ui_bridge;

#[cfg(test)]
mod tests;

pub use authority::{ActiveConversation, Leaving, LiveConversation};
pub use hold::{project_conversation_hold, HeldByConversation};
pub use instance::ConversationInstanceId;
pub use ledger::{
    release_narrative_inputs, NarrativeInputLedger, NarrativeInputPlugin, NarrativeInputWriter,
};
pub use music::NarrativeMusicRequest;
pub use opening::{conversation_entry, npc_talk_dialogue_id, ConversationAvailability, ConversationRefusal, DialogueDispatch};
pub use plugin::ConversationPlugin;
pub use rooms::{log_conversation_changes_in_rooms, retract_room_conversations, ConversationsInRooms};
pub use membership::{join_descriptor, leave_descriptor};
pub use rules::{
    break_dialogue_on_hit_or_separation, interrupt_a_conversation_on_a_threat, within_earshot, ConversationCutBark, EARSHOT,
    INTERRUPTED_SUFFIX,
};
pub use ui_bridge::{
    close_conversation_on_narrative_end, project_the_dialog_ui_from_the_conversation,
    publish_the_narrative_end, speaking_conversation_instance, speaking_room, ConversationEnded, PresentedConversation,
    RunnerConversation, SlotConversation, SpeakingConversation,
};

// Domain-owned rollback declaration; the host supplies the backend registrar.
mod rollback_registration;
pub use rollback_registration::register_rollback_state;

/// This domain's part in the rewind and the session ([`DomainDeclaration`](ambition_platformer2d_core::snapshot::DomainDeclaration)).
pub struct ConversationDomain;

impl ambition_platformer2d_core::snapshot::DomainDeclaration for ConversationDomain {
    fn rollback_rows<R: ambition_platformer2d_core::snapshot::RollbackRegistrar>(registrar: &mut R) {
        register_rollback_state(registrar);
    }
    /// A conversation belongs to the session that opened it. Its participants
    /// are despawned with that session, and the next one must not begin with
    /// this state in its first snapshot or input declaration.
    fn session<S: ambition_platformer2d_core::snapshot::SessionRegistrar>(session: &mut S) {
        session.reset_with_each_session::<ActiveConversation>();
    }
}
